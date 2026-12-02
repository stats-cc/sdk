"""Generates the models, request parameters, slug types and `SiegeConfig` from the pinned OpenAPI document.

    uv run python scripts/generate.py           write the four generated files
    uv run python scripts/generate.py --check   exit 1 when a committed file is stale

`types/siege.py` holds a pydantic model per schema, from datamodel-code-generator. `types/params.py` holds a TypedDict
per operation of its query parameters or JSON body, which the client's methods take as keyword arguments.
`types/slugs.py` holds a `NewType` per config collection, and `types/config.py` the `SiegeConfig` lookups, both from
openapi/slugs.json, which also says which model fields and parameters carry each slug type.
"""

from __future__ import annotations

import ast
import copy
import json
import keyword
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
OPENAPI = ROOT.parent.parent / "openapi"
DOCUMENT = OPENAPI / "siege.json"
SLUG_MAPPING = OPENAPI / "slugs.json"
TYPES = ROOT / "src" / "statscc" / "types"
MODELS = TYPES / "siege.py"
PARAMS = TYPES / "params.py"
SLUGS = TYPES / "slugs.py"
SIEGE_CONFIG = TYPES / "config.py"
SCHEMA_PREFIX = "#/components/schemas/"

# Bounds and patterns describe what the API sends but would make a model refuse a response that strays, and a
# bounded integer list item becomes a wrapper class. The models leave them out, and the docs keep them
DROPPED_KEYWORDS = {
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "minLength",
    "maxLength",
    "minItems",
    "maxItems",
    "pattern",
}

PARAMS_DOC = """Keyword arguments of the client's methods: each operation's query parameters or JSON body.

A parameter that carries a slug takes its slug type or a plain `str`."""

SLUGS_DOC = """The slug types: one `NewType` over `str` per collection of `GET /v2/config`.

A slug names an entry of one collection, and its type says which, so a type checker refuses a `MapSlug` where a
`RankSlug` belongs. Make one from a literal with its constructor, `RankSlug("v7-gold-ii")`. The SDK never checks a
slug's value: an unknown one is sent as given, and a lookup of one finds nothing."""

SIEGE_CONFIG_DOC = "`SiegeConfig`: one `GET /v2/config` response, with a lookup per collection."

SIEGE_CONFIG_CLASS = '''@dataclass(frozen=True)
class SiegeConfig:
    """One `GET /v2/config` response, with a lookup per collection that takes only that collection's slug type.

    `client.config.cached()` returns one from the client's cache, and `SiegeConfig.from_entity` wraps a response
    fetched any other way.
    """

    data: ConfigEntity
    """The response, as `client.config.get()` returns it."""

    fetched_at: datetime
    """When the response was fetched, in UTC."""

    @classmethod
    def from_entity(cls, entity: ConfigEntity) -> SiegeConfig:
        """Wrap a `ConfigEntity`, as fetched now."""
        return cls(data=entity, fetched_at=datetime.now(UTC))
'''

Schema = dict[str, Any]


@dataclass(frozen=True)
class SlugField:
    """A model field that carries a slug, and where in its type the slug sits."""

    schema: str
    property: str | None
    shape: str


@dataclass(frozen=True)
class SlugKind:
    """One config collection, its slug type and lookup, and every field and parameter that carries its slug."""

    collection: str
    entity: str
    type: str
    lookup: str
    fields: list[SlugField]
    parameters: dict[tuple[str, str], list[str]]
    """The extra values each parameter takes, keyed by operation id and parameter name."""


def main() -> int:
    """Write or check every generated file."""
    document: Schema = json.loads(DOCUMENT.read_text(encoding="utf-8"))
    kinds = read_kinds(json.loads(SLUG_MAPPING.read_text(encoding="utf-8")))
    fill_dangling_schemas(document)
    outputs = {
        MODELS: generate_models(document, kinds),
        PARAMS: generate_params(document, kinds),
        SLUGS: generate_slugs(document, kinds),
        SIEGE_CONFIG: generate_siege_config(kinds),
    }

    if "--check" in sys.argv:
        stale = [path for path, text in outputs.items() if read(path) != text]

        for path in stale:
            print(f"{path.relative_to(ROOT)} is stale, run `uv run python scripts/generate.py`", file=sys.stderr)

        if not stale:
            print("generated types are current")
        return 1 if stale else 0

    for path, text in outputs.items():
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {path.relative_to(ROOT)}")

    return 0


def read_kinds(mapping: Schema) -> list[SlugKind]:
    """The slug kinds openapi/slugs.json lists, with the Python names it gives each."""
    return [
        SlugKind(
            collection=kind["collection"],
            entity=kind["entity"],
            type=kind["type"]["python"],
            lookup=kind["lookup"]["python"],
            fields=[SlugField(field["schema"], field.get("property"), field["shape"]) for field in kind["fields"]],
            parameters={
                (parameter["operation"], parameter["name"]): parameter.get("also", [])
                for parameter in kind.get("parameters", [])
            },
        )
        for kind in mapping["kinds"]
    ]


def read(path: Path) -> str:
    """Return a file's text, or an empty string when it does not exist."""
    return path.read_text(encoding="utf-8") if path.exists() else ""


def fill_dangling_schemas(document: Schema) -> None:
    """Add an empty schema for each `#/components/schemas/*` reference the document makes but does not define."""
    schemas: Schema = document.setdefault("components", {}).setdefault("schemas", {})
    referenced: set[str] = set()

    def visit(node: Any) -> None:
        if isinstance(node, list):
            for item in node:
                visit(item)
        elif isinstance(node, dict):
            ref = node.get("$ref")
            if isinstance(ref, str) and ref.startswith(SCHEMA_PREFIX):
                referenced.add(ref.removeprefix(SCHEMA_PREFIX))

            for value in node.values():
                visit(value)

    visit(document)

    for name in sorted(referenced - schemas.keys()):
        print(f"openapi/siege.json references the undefined schema {name}, typed as Any", file=sys.stderr)
        schemas[name] = {"description": "Referenced but not defined by openapi/siege.json"}


def generate_models(document: Schema, kinds: list[SlugKind]) -> str:
    """Run datamodel-code-generator over the simplified document, then give each slug field its slug type."""
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / "siege.json"
        target = Path(directory) / "siege.py"
        source.write_text(json.dumps(simplify(document)), encoding="utf-8")
        subprocess.run(
            [
                sys.executable,
                "-m",
                "datamodel_code_generator",
                "--input",
                str(source),
                "--input-file-type",
                "openapi",
                "--output",
                str(target),
                "--output-model-type",
                "pydantic_v2.BaseModel",
                "--target-python-version",
                "3.11",
                "--use-annotated",
                "--use-standard-collections",
                "--use-union-operator",
                "--enum-field-as-literal",
                "all",
                "--use-schema-description",
                "--use-field-description",
                "--disable-timestamp",
                "--extra-fields",
                "allow",
                "--use-double-quotes",
                "--collapse-root-models",
                "--keep-model-order",
                "--formatters",
                "ruff-format",
            ],
            check=True,
        )

        body = target.read_text(encoding="utf-8")

    lines = body.splitlines(keepends=True)

    while lines and lines[0].startswith("#"):
        lines.pop(0)

    code = apply_slug_types("".join(lines).lstrip("\n").replace("\r\n", "\n"), document, kinds)
    code = add_import(code, "from .slugs import " + ", ".join(sorted(kind.type for kind in kinds)))
    names = sorted(re.findall(r"^class (\w+)\(", code, flags=re.MULTILINE))
    exports = "\n\n__all__ = [\n" + "".join(f'    "{name}",\n' for name in names) + "]\n"
    return ruff_format(header("openapi/siege.json and openapi/slugs.json") + code + exports)


def simplify(node: Any) -> Any:
    """Return a copy of a schema shaped for the models: uuids as plain strings, no bounds, one-member unions inlined."""
    if isinstance(node, list):
        return [simplify(item) for item in node]

    if not isinstance(node, dict):
        return node

    out: Schema = {key: simplify(value) for key, value in node.items() if key not in DROPPED_KEYWORDS}

    if out.get("format") == "uuid":
        del out["format"]

    for union in ("oneOf", "anyOf"):
        members = out.get(union)
        if isinstance(members, list) and len(members) == 1 and isinstance(members[0], dict):
            del out[union]
            inner: Schema = members[0]
            description = out.get("description", inner.get("description"))
            out = {**inner, **out}
            if description is not None:
                out["description"] = description

    return out


def apply_slug_types(code: str, document: Schema, kinds: list[SlugKind]) -> str:
    """Replace `str` with the slug type in every field openapi/slugs.json lists, at the place its shape names."""
    tree = ast.parse(code)
    classes = {node.name: node for node in tree.body if isinstance(node, ast.ClassDef)}
    changed: dict[int, ast.AnnAssign] = {}

    for kind in kinds:
        for slug_field in kind.fields:
            for schema, prop in field_targets(slug_field, classes, document):
                node = find_field(classes, schema, prop)
                slot = slug_slot(node.annotation, slug_field.shape, f"{schema}.{prop}")
                slot.id = kind.type
                changed[node.lineno] = node

    lines = code.splitlines(keepends=True)

    for node in sorted(changed.values(), key=lambda node: node.lineno, reverse=True):
        annotation = node.annotation
        first, last = annotation.lineno - 1, (annotation.end_lineno or annotation.lineno) - 1
        before = lines[first][: annotation.col_offset]
        after = lines[last][annotation.end_col_offset or 0 :]
        lines[first : last + 1] = [before + ast.unparse(annotation) + after]

    return "".join(lines)


def add_import(code: str, statement: str) -> str:
    """Add an import after the module's last top-level import."""
    imports = [node for node in ast.parse(code).body if isinstance(node, ast.Import | ast.ImportFrom)]
    lines = code.splitlines(keepends=True)
    end = imports[-1].end_lineno or imports[-1].lineno
    return "".join([*lines[:end], statement + "\n", *lines[end:]])


def field_targets(slug_field: SlugField, classes: dict[str, ast.ClassDef], document: Schema) -> list[tuple[str, str]]:
    """The model fields a listed field lands in.

    A field with no property names a schema that is itself a map, which the models inline into every property that
    refers to it.
    """
    if slug_field.property is not None:
        return [(slug_field.schema, slug_field.property)]

    if slug_field.schema in classes:
        raise SystemExit(f"{slug_field.schema} is a model of its own, so a slug field must name its property")

    ref = SCHEMA_PREFIX + slug_field.schema
    targets: list[tuple[str, str]] = []

    for name, schema in document["components"]["schemas"].items():
        for part in [schema, *schema.get("allOf", [])]:
            targets.extend((name, prop) for prop, spec in part.get("properties", {}).items() if spec.get("$ref") == ref)

    if not targets:
        raise SystemExit(f"no property refers to {slug_field.schema}")
    return targets


def find_field(classes: dict[str, ast.ClassDef], schema: str, prop: str) -> ast.AnnAssign:
    """The annotated field `prop` of the model `schema`."""
    model = classes.get(schema)

    if model is None:
        raise SystemExit(f"openapi/slugs.json lists {schema}, which has no model")

    for node in model.body:
        if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name) and node.target.id == prop:
            return node

    raise SystemExit(f"openapi/slugs.json lists {schema}.{prop}, which the model does not have")


def slug_slot(annotation: ast.expr, shape: str, where: str) -> ast.Name:
    """The `str` in a field's annotation that a slug of this shape replaces."""
    match shape:
        case "value":
            slot = unwrap(annotation)
        case "items":
            slot = type_arguments(unwrap(annotation), "list", where)[0]
        case "keys":
            slot = type_arguments(unwrap(annotation), "dict", where)[0]
        case "values.keys":
            inner = unwrap(type_arguments(unwrap(annotation), "dict", where)[1])
            slot = type_arguments(inner, "dict", where)[0]
        case _:
            raise SystemExit(f"{where}: unknown slug shape {shape!r}")

    if not isinstance(slot, ast.Name) or slot.id != "str":
        raise SystemExit(f"{where}: expected `str` as the {shape}, found `{ast.unparse(annotation)}`")
    return slot


def unwrap(annotation: ast.expr) -> ast.expr:
    """The type inside `Annotated[...]` and a `| None`."""
    match annotation:
        case ast.Subscript(value=ast.Name(id="Annotated"), slice=ast.Tuple(elts=[inner, *_])):
            annotation = inner

    match annotation:
        case ast.BinOp(left=inner, op=ast.BitOr(), right=ast.Constant(value=None)):
            return inner
        case _:
            return annotation


def type_arguments(annotation: ast.expr, generic: str, where: str) -> list[ast.expr]:
    """The arguments of `list[...]` or `dict[...]`."""
    match annotation:
        case ast.Subscript(value=ast.Name(id=name), slice=ast.Tuple(elts=arguments)) if name == generic:
            return arguments
        case ast.Subscript(value=ast.Name(id=name), slice=argument) if name == generic:
            return [argument]
        case _:
            raise SystemExit(f"{where}: expected a {generic}, found `{ast.unparse(annotation)}`")


def generate_params(document: Schema, kinds: list[SlugKind]) -> str:
    """Render a TypedDict per operation with query parameters or a JSON body."""
    schemas: Schema = document["components"]["schemas"]
    slug_parameters = {key: kind.type for kind in kinds for key in kind.parameters}
    blocks: list[str] = []
    names: list[str] = []
    slug_types: set[str] = set()
    needs_datetime = False

    for path, item in sorted(document["paths"].items()):
        for method, operation in sorted(item.items()):
            fields: list[tuple[str, str, bool, str]] = []

            for parameter in operation.get("parameters", []):
                if parameter.get("in") != "query":
                    continue
                slug_type = slug_parameters.get((operation["operationId"], parameter["name"]))
                annotation = python_type(parameter.get("schema", {}), schemas)
                if slug_type is not None:
                    annotation = f"{slug_type} | str"
                    slug_types.add(slug_type)

                fields.append(
                    (parameter["name"], annotation, bool(parameter.get("required")), parameter.get("description", ""))
                )

            body = operation.get("requestBody", {}).get("content", {}).get("application/json", {}).get("schema")

            if body is not None:
                resolved = resolve(body, schemas)
                required = set(resolved.get("required", []))

                for name, schema in resolved.get("properties", {}).items():
                    fields.append((name, python_type(schema, schemas), name in required, schema.get("description", "")))

            if not fields:
                continue

            name = pascal(operation["operationId"]) + "Params"
            names.append(name)
            needs_datetime = needs_datetime or any("datetime" in annotation for _, annotation, _, _ in fields)
            where = "query parameters" if body is None else "JSON body"
            lines = [f"class {name}(TypedDict, total=False):", f'    """The {where} of `{method.upper()} {path}`."""']

            for field, annotation, is_required, description in fields:
                if not field.isidentifier() or keyword.iskeyword(field):
                    raise SystemExit(f"{operation['operationId']}: {field!r} is not a Python identifier")
                wrapped = f"Required[{annotation}]" if is_required else annotation
                lines.append("")
                lines.append(f"    {field}: {wrapped}")
                if description:
                    lines.append(docstring(description, indent="    "))

            blocks.append("\n".join(lines))

    imports = ["from collections.abc import Sequence"]

    if needs_datetime:
        imports.append("from datetime import datetime")

    imports.extend(["from typing import Literal", "", "from typing_extensions import Required, TypedDict", ""])
    imports.append("from .slugs import " + ", ".join(sorted(slug_types)))
    return render_module("openapi/siege.json and openapi/slugs.json", PARAMS_DOC, imports, names, blocks)


def resolve(schema: Schema, schemas: Schema) -> Schema:
    """Follow a `$ref` to its component schema."""
    ref = schema.get("$ref")

    if isinstance(ref, str) and ref.startswith(SCHEMA_PREFIX):
        return resolve(schemas[ref.removeprefix(SCHEMA_PREFIX)], schemas)
    return schema


def python_type(schema: Schema, schemas: Schema) -> str:
    """The annotation a caller passes for a parameter of this schema."""
    schema = resolve(copy.deepcopy(schema), schemas)
    kind: Any = schema.get("type")

    if isinstance(kind, list):
        kinds = [k for k in kind if k != "null"]
        kind = kinds[0] if len(kinds) == 1 else None

    if "enum" in schema:
        return "Literal[" + ", ".join(json.dumps(value) for value in schema["enum"]) + "]"
    if kind == "array":
        return f"Sequence[{python_type(schema.get('items', {}), schemas)}]"
    if kind == "string" and schema.get("format") == "date-time":
        return "datetime | str"
    return {"string": "str", "integer": "int", "number": "float", "boolean": "bool"}.get(str(kind), "str")


def generate_slugs(document: Schema, kinds: list[SlugKind]) -> str:
    """Render a `NewType` per config collection, and a constant per extra value a parameter takes."""
    schemas: Schema = document["components"]["schemas"]
    constants: dict[str, tuple[str, str, str]] = {}
    blocks: list[str] = []

    for kind in kinds:
        example = schemas[kind.entity]["properties"]["slug"]["example"]
        blocks.append(
            f'{kind.type} = NewType("{kind.type}", str)\n'
            f'"""A key of `{kind.collection}` in `GET /v2/config`, such as `{example}`."""'
        )

        for value in sorted({value for extra in kind.parameters.values() for value in extra}):
            name = f"{value}_{kind.collection}".upper()
            constants[name] = (kind.type, value, kind.collection)

    for name, (slug_type, value, collection) in constants.items():
        blocks.append(
            f'{name}: Final = {slug_type}("{value}")\n'
            f'"""`{value}`, which a parameter taking a `{slug_type}` also accepts. It names no entry of\n'
            f'`{collection}`.\n"""'
        )

    names = [kind.type for kind in kinds] + list(constants)
    return render_module("openapi/slugs.json", SLUGS_DOC, ["from typing import Final, NewType"], names, blocks)


def generate_siege_config(kinds: list[SlugKind]) -> str:
    """Render `SiegeConfig`, a frozen wrapper of one `ConfigEntity` with a lookup per collection."""
    lookups = "".join(
        f"\n    def {kind.lookup}(self, slug: {kind.type}) -> {kind.entity} | None:\n"
        f'        """The entry of `{kind.collection}` under `slug`, or `None` when there is none."""\n'
        f"        return self.data.{kind.collection}.get(slug)\n"
        for kind in kinds
    )

    imports = [
        "from __future__ import annotations",
        "",
        "from dataclasses import dataclass",
        "from datetime import UTC, datetime",
        "",
        "from .siege import " + ", ".join(sorted({"ConfigEntity", *(kind.entity for kind in kinds)})),
        "from .slugs import " + ", ".join(sorted(kind.type for kind in kinds)),
    ]

    return render_module(
        "openapi/slugs.json", SIEGE_CONFIG_DOC, imports, ["SiegeConfig"], [SIEGE_CONFIG_CLASS + lookups]
    )


def render_module(sources: str, doc: str, imports: list[str], names: list[str], blocks: list[str]) -> str:
    """Assemble and format a generated module: its header, docstring, imports, `__all__` and body."""
    module_doc = f'"""{doc}"""' if "\n" not in doc else f'"""{doc}\n"""'
    exports = "__all__ = [\n" + "".join(f'    "{name}",\n' for name in sorted(names)) + "]"
    return ruff_format("\n\n".join([header(sources) + module_doc, "\n".join(imports), exports, *blocks]) + "\n")


def header(sources: str) -> str:
    """The first line of every generated file."""
    return f"# Generated by scripts/generate.py from {sources}. Do not edit by hand.\n"


def ruff_format(source: str) -> str:
    """Format Python source as ruff would, without the exclusion that keeps generated files out of `ruff check`."""
    result = subprocess.run(
        [sys.executable, "-m", "ruff", "format", "--isolated", "--line-length", "120", "--stdin-filename", "x.py", "-"],
        input=source.encode(),
        capture_output=True,
        check=True,
        cwd=ROOT,
    )

    return result.stdout.decode().replace("\r\n", "\n")


def pascal(operation_id: str) -> str:
    """`get_profile_matches` to `GetProfileMatches`."""
    return "".join(part.capitalize() for part in operation_id.split("_"))


def docstring(text: str, indent: str) -> str:
    """An attribute docstring, quotes escaped."""
    body = text.strip().replace("\\", "\\\\").replace('"""', '\\"\\"\\"')

    if "\n" not in body:
        return f'{indent}"""{body}"""'

    inner = "\n".join(f"{indent}{line}" if line else "" for line in body.splitlines())
    return f'{indent}"""\n{inner}\n{indent}"""'


if __name__ == "__main__":
    raise SystemExit(main())
