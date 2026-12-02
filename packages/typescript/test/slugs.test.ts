// Every field openapi/slugs.json lists carries its slug type in the generated types, on its schema and on every schema
// that includes that schema through allOf, read through the type checker as a developer's editor reads it

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import ts from "typescript";
import { describe, expect, it } from "vitest";

interface Field {
	schema: string;
	property?: string;
	shape: "value" | "items" | "keys" | "values.keys";
}

interface Kind {
	kind: string;
	type: { typescript: string };
	fields: Field[];
}

interface Schema {
	allOf?: { $ref?: string }[];
}

const read = (path: string): unknown => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const KINDS = (read("../../../openapi/slugs.json") as { kinds: Kind[] }).kinds;
const SCHEMAS = (read("../../../openapi/siege.json") as { components: { schemas: Record<string, Schema> } }).components
	.schemas;

const GENERATED = fileURLToPath(new URL("../src/generated/", import.meta.url));
const program = ts.createProgram([`${GENERATED}siege.ts`], { strict: true, noEmit: true });
const checker = program.getTypeChecker();

describe("the slug types", () => {
	it.each(KINDS)("type every field of $kind on every schema that carries it", (kind) => {
		const slug = describeType(exported("slugs.ts", kind.type.typescript));
		const wrong: string[] = [];

		for (const field of kind.fields) {
			for (const name of Object.keys(SCHEMAS).filter((schema) => carries(schema, field))) {
				let type = schemaType(name);
				if (field.property !== undefined) type = propertyType(type, field.property);

				const held = describeType(withoutAlso(slot(type, field.shape)));
				if (held !== slug) wrong.push(`${name}.${field.property ?? ""} holds ${held}`);
			}
		}

		expect(wrong).toEqual([]);
	});
});

/** Whether the schema `name` holds the field: it is the listed schema, or includes it through allOf */
function carries(name: string, field: Field): boolean {
	return name === field.schema || (field.property !== undefined && includes(name, field.schema));
}

function includes(name: string, base: string): boolean {
	return (SCHEMAS[name]?.allOf ?? []).some((part) => {
		const parent = part.$ref?.split("/").at(-1);
		return parent !== undefined && (parent === base || includes(parent, base));
	});
}

/** The declared type of a type alias the generated file `file` exports */
function exported(file: string, name: string): ts.Type {
	const source = program.getSourceFile(`${GENERATED}${file}`);
	const module = source && checker.getSymbolAtLocation(source);
	const symbol = module && checker.getExportsOfModule(module).find((candidate) => candidate.name === name);
	if (symbol === undefined) throw new Error(`${file} exports no ${name}`);
	return checker.getDeclaredTypeOfSymbol(symbol);
}

/** `components["schemas"][name]` */
function schemaType(name: string): ts.Type {
	return propertyType(propertyType(exported("siege.ts", "components"), "schemas"), name);
}

function propertyType(type: ts.Type, name: string): ts.Type {
	const symbol = checker.getPropertyOfType(type, name);
	if (symbol === undefined) throw new Error(`${checker.typeToString(type)} has no property ${name}`);
	return checker.getNonNullableType(checker.getTypeOfSymbol(symbol));
}

/** The type in the place of `type` that a slugs.json shape points at */
function slot(type: ts.Type, shape: Field["shape"]): ts.Type | undefined {
	switch (shape) {
		case "value":
			return type;
		case "items":
			return type.getNumberIndexType();
		case "keys":
			return indexInfo(type)?.keyType;
		case "values.keys": {
			const values = indexInfo(type)?.type;
			return values && indexInfo(values)?.keyType;
		}
	}
}

/** The index signature of a map type */
function indexInfo(map: ts.Type): ts.IndexInfo | undefined {
	return checker.getIndexInfosOfType(map)[0];
}

/** The slug type without the extra values a field with `also` takes, such as `"all"` */
function withoutAlso(type: ts.Type | undefined): ts.Type | undefined {
	const slugs = type?.isUnion() ? type.types.filter((member) => !member.isStringLiteral()) : [type];
	return slugs.length === 1 ? slugs[0] : type;
}

/** A type written out in full, so a slug type reads the same whether a map key keeps its alias or not */
function describeType(type: ts.Type | undefined): string {
	const flags = ts.TypeFormatFlags.InTypeAlias | ts.TypeFormatFlags.NoTruncation;
	return type === undefined ? "nothing" : checker.typeToString(type, undefined, flags);
}
