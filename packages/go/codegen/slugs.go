package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"go/ast"
	"go/format"
	"go/parser"
	"go/token"
	"reflect"
	"slices"
	"strconv"
	"strings"
)

// slugMap is openapi/slugs.json: which fields and parameters carry which kind of config slug.
type slugMap struct {
	Kinds []slugKind `json:"kinds"`
}

// slugKind is one config collection and every place its slugs appear.
type slugKind struct {
	Kind       string            `json:"kind"`
	Collection string            `json:"collection"`
	Entity     string            `json:"entity"`
	Type       map[string]string `json:"type"`
	Lookup     map[string]string `json:"lookup"`
	Fields     []slugField       `json:"fields"`
	Parameters []slugParameter   `json:"parameters"`
}

// slugField is a schema property that carries a slug, or the schema itself when Property is empty.
type slugField struct {
	Schema   string   `json:"schema"`
	Property string   `json:"property"`
	Shape    string   `json:"shape"`
	Also     []string `json:"also"`
}

// slugParameter is an operation parameter that carries a slug.
type slugParameter struct {
	Operation string   `json:"operation"`
	Name      string   `json:"name"`
	In        string   `json:"in"`
	Also      []string `json:"also"`
}

// configField is the ConfigEntity field that holds a collection: its Go name, and its map's key and value types.
type configField struct {
	name, key, value string
}

func readSlugs(text []byte) (*slugMap, error) {
	var slugs slugMap
	if err := json.Unmarshal(text, &slugs); err != nil {
		return nil, fmt.Errorf("parsing openapi/slugs.json: %w", err)
	}

	for _, kind := range slugs.Kinds {
		if kind.Type["go"] == "" || kind.Lookup["go"] == "" {
			return nil, fmt.Errorf("openapi/slugs.json: %s has no Go type or lookup name", kind.Kind)
		}
	}

	return &slugs, nil
}

// typeNames are the Go names of the slug types.
func (s *slugMap) typeNames() map[string]bool {
	names := map[string]bool{}

	for _, kind := range s.Kinds {
		names[kind.Type["go"]] = true
	}

	return names
}

// applySlugTypes gives every field and query parameter openapi/slugs.json lists its slug type. A response field keeps
// its shape, a nullable one staying a pointer. An optional query parameter becomes a plain value, sent only when not
// empty, so a caller can set it to an untyped string constant. A path parameter is a method argument, typed by hand.
// A field listed on a schema is retyped on every schema that includes it through allOf too, since oapi-codegen copies
// the fields into each. Any entry that names a field the code does not have fails generation, so the two files cannot
// drift apart.
func applySlugTypes(source []byte, slugs *slugMap, derived map[string][]string) ([]byte, error) {
	files := token.NewFileSet()

	file, err := parser.ParseFile(files, "generated.go", source, parser.ParseComments)
	if err != nil {
		return nil, fmt.Errorf("parsing the generated code: %w", err)
	}

	types := typeSpecs(file)

	for _, kind := range slugs.Kinds {
		slug := kind.Type["go"]

		for _, field := range kind.Fields {
			for _, schema := range append([]string{field.Schema}, derived[field.Schema]...) {
				field.Schema = schema

				if err := retypeField(types, field, slug); err != nil {
					return nil, fmt.Errorf("openapi/slugs.json: %s.%s: %w", schema, field.Property, err)
				}
			}
		}

		for _, parameter := range kind.Parameters {
			if parameter.In != "query" {
				continue
			}

			if err := retypeParameter(types, parameter, slug); err != nil {
				return nil, fmt.Errorf("openapi/slugs.json: %s %s: %w", parameter.Operation, parameter.Name, err)
			}
		}
	}

	var out bytes.Buffer
	if err := format.Node(&out, files, file); err != nil {
		return nil, err
	}

	return out.Bytes(), nil
}

// derivedSchemas maps each schema to every schema that includes it through allOf, directly or through another.
func derivedSchemas(documentText []byte) (map[string][]string, error) {
	var document struct {
		Components struct {
			Schemas map[string]struct {
				AllOf []struct {
					Ref string `json:"$ref"`
				} `json:"allOf"`
			} `json:"schemas"`
		} `json:"components"`
	}

	if err := json.Unmarshal(documentText, &document); err != nil {
		return nil, fmt.Errorf("parsing openapi/siege.json: %w", err)
	}

	direct := map[string][]string{}

	for name, schema := range document.Components.Schemas {
		for _, part := range schema.AllOf {
			if base, ok := strings.CutPrefix(part.Ref, schemaRef); ok {
				direct[base] = append(direct[base], name)
			}
		}
	}

	derived := map[string][]string{}

	for base := range direct {
		pending := slices.Clone(direct[base])

		for len(pending) > 0 {
			name := pending[0]
			pending = append(pending[1:], direct[name]...)
			derived[base] = append(derived[base], name)
		}

		slices.Sort(derived[base])
	}

	return derived, nil
}

// typeSpecs indexes the file's type declarations by name.
func typeSpecs(file *ast.File) map[string]*ast.TypeSpec {
	specs := map[string]*ast.TypeSpec{}

	for _, decl := range file.Decls {
		gen, ok := decl.(*ast.GenDecl)
		if !ok || gen.Tok != token.TYPE {
			continue
		}

		for _, spec := range gen.Specs {
			typeSpec := spec.(*ast.TypeSpec)
			specs[typeSpec.Name.Name] = typeSpec
		}
	}

	return specs
}

func retypeField(types map[string]*ast.TypeSpec, field slugField, slug string) error {
	spec, ok := types[field.Schema]
	if !ok {
		return fmt.Errorf("no type %s", field.Schema)
	}

	if field.Property == "" {
		return retype(&spec.Type, field.Shape, slug, true)
	}

	target, err := structField(spec, "json", field.Property)
	if err != nil {
		return err
	}

	return retype(&target.Type, field.Shape, slug, true)
}

func retypeParameter(types map[string]*ast.TypeSpec, parameter slugParameter, slug string) error {
	name := paramsTypeName(parameter.Operation)

	spec, ok := types[name]
	if !ok {
		return fmt.Errorf("no type %s", name)
	}

	target, err := structField(spec, "form", parameter.Name)
	if err != nil {
		return err
	}

	if _, isArray := target.Type.(*ast.ArrayType); isArray {
		return retype(&target.Type, "items", slug, false)
	}

	return retype(&target.Type, "value", slug, false)
}

// paramsTypeName is the name oapi-codegen gives an operation's query parameters, such as GetModeLeaderboardParams for
// get_mode_leaderboard.
func paramsTypeName(operation string) string {
	var name strings.Builder

	for word := range strings.SplitSeq(operation, "_") {
		if word != "" {
			name.WriteString(strings.ToUpper(word[:1]) + word[1:])
		}
	}

	return name.String() + "Params"
}

// structField finds the field of a struct type whose tag key names it.
func structField(spec *ast.TypeSpec, key, name string) (*ast.Field, error) {
	structType, ok := spec.Type.(*ast.StructType)
	if !ok {
		return nil, fmt.Errorf("%s is not a struct", spec.Name.Name)
	}

	for _, field := range structType.Fields.List {
		if field.Tag == nil {
			continue
		}

		tag, _ := strconv.Unquote(field.Tag.Value)
		value, _, _ := strings.Cut(reflect.StructTag(tag).Get(key), ",")

		if value == name {
			return field, nil
		}
	}

	return nil, fmt.Errorf("%s has no field tagged %s:%q", spec.Name.Name, key, name)
}

// retype replaces the string a shape names with slug: the value itself, an array's elements, a map's keys or the keys
// of a map's inner maps. With keepPointer, a pointer to a string becomes a pointer to slug, and without it, the slug
// itself.
func retype(expr *ast.Expr, shape, slug string, keepPointer bool) error {
	switch shape {
	case "value":
		if star, ok := (*expr).(*ast.StarExpr); ok {
			if !keepPointer {
				*expr = star.X
			}

			return rename(&star.X, slug)
		}

		return rename(expr, slug)

	case "items":
		array, ok := (*expr).(*ast.ArrayType)
		if !ok {
			return errors.New("an items slug on a field that is not a slice")
		}

		return rename(&array.Elt, slug)

	case "keys":
		mapType, ok := (*expr).(*ast.MapType)
		if !ok {
			return errors.New("a keys slug on a field that is not a map")
		}

		return rename(&mapType.Key, slug)

	case "values.keys":
		outer, ok := (*expr).(*ast.MapType)
		if !ok {
			return errors.New("a values.keys slug on a field that is not a map")
		}

		inner, ok := outer.Value.(*ast.MapType)
		if !ok {
			return errors.New("a values.keys slug on a map whose values are not maps")
		}

		return rename(&inner.Key, slug)

	default:
		return fmt.Errorf("unknown shape %q", shape)
	}
}

// rename turns the string at expr into slug, refusing any other type so a field the document retypes is noticed.
func rename(expr *ast.Expr, slug string) error {
	ident, ok := (*expr).(*ast.Ident)
	if !ok || ident.Name != "string" {
		return errors.New("the slug's place is not a string")
	}

	ident.Name = slug

	return nil
}

// configFields reads the ConfigEntity field that holds each collection, by the collection's JSON name.
func configFields(source []byte) (map[string]configField, error) {
	file, err := parser.ParseFile(token.NewFileSet(), "generated.go", source, 0)
	if err != nil {
		return nil, err
	}

	spec, ok := typeSpecs(file)["ConfigEntity"]
	if !ok {
		return nil, errors.New("no type ConfigEntity")
	}

	fields := map[string]configField{}

	for _, field := range spec.Type.(*ast.StructType).Fields.List {
		mapType, isMap := field.Type.(*ast.MapType)
		if field.Tag == nil || !isMap {
			continue
		}

		tag, _ := strconv.Unquote(field.Tag.Value)
		collection, _, _ := strings.Cut(reflect.StructTag(tag).Get("json"), ",")
		key, _ := mapType.Key.(*ast.Ident)
		value, _ := mapType.Value.(*ast.Ident)

		if key != nil && value != nil {
			fields[collection] = configField{name: field.Names[0].Name, key: key.Name, value: value.Name}
		}
	}

	return fields, nil
}

// slugsSource writes generated_slugs.go: a type per kind of slug, a constant per extra value a field takes, and a
// lookup per collection on SiegeConfig.
func slugsSource(slugs *slugMap, config map[string]configField) ([]byte, error) {
	var out bytes.Buffer

	out.WriteString(header + "package statscc\n")

	for _, kind := range slugs.Kinds {
		writeComment(&out, fmt.Sprintf("%s is a key of %s in GET /v2/config, which [SiegeConfig.%s] looks up.",
			kind.Type["go"], kind.Collection, kind.Lookup["go"]))
		fmt.Fprintf(&out, "type %s string\n", kind.Type["go"])
	}

	for _, kind := range slugs.Kinds {
		if err := writeExtraValues(&out, kind); err != nil {
			return nil, err
		}
	}

	for _, kind := range slugs.Kinds {
		field, ok := config[kind.Collection]
		if !ok || field.key != kind.Type["go"] || field.value != kind.Entity {
			return nil, fmt.Errorf("ConfigEntity has no map[%s]%s tagged %s", kind.Type["go"], kind.Entity,
				kind.Collection)
		}

		writeComment(&out, fmt.Sprintf("%s returns the [%s] keyed by slug in %s, and whether there is one.",
			kind.Lookup["go"], kind.Entity, kind.Collection))
		fmt.Fprintf(&out, "func (c *SiegeConfig) %s(slug %s) (%s, bool) {\n",
			kind.Lookup["go"], kind.Type["go"], kind.Entity)
		fmt.Fprintf(&out, "\tentry, ok := c.entity().%s[slug]\n\treturn entry, ok\n}\n", field.name)
	}

	return format.Source(out.Bytes())
}

// writeExtraValues writes a constant for each value beyond the collection's slugs that a field or parameter of the kind
// takes. Only all, for every entry at once, is known, so another value fails generation until it has a name.
func writeExtraValues(out *bytes.Buffer, kind slugKind) error {
	extra := map[string]bool{}

	for _, field := range kind.Fields {
		for _, value := range field.Also {
			extra[value] = true
		}
	}

	for _, parameter := range kind.Parameters {
		for _, value := range parameter.Also {
			extra[value] = true
		}
	}

	for value := range extra {
		if value != "all" {
			return fmt.Errorf("openapi/slugs.json: %s takes %q, which has no Go name", kind.Kind, value)
		}

		name := "All" + camel(kind.Collection)
		writeComment(out, fmt.Sprintf("%s is the [%s] that stands for every entry of %s at once. It is a key of "+
			"none, so a lookup of it finds nothing.", name, kind.Type["go"], kind.Collection))
		fmt.Fprintf(out, "const %s %s = %q\n", name, kind.Type["go"], value)
	}

	return nil
}

// writeComment writes text as a doc comment after a blank line, wrapped at the package's 120 columns.
func writeComment(out *bytes.Buffer, text string) {
	const width = 120 - len("// ")

	out.WriteString("\n//")

	column := 0

	for word := range strings.FieldsSeq(text) {
		if column > 0 && column+1+len(word) > width {
			out.WriteString("\n//")

			column = 0
		}

		out.WriteString(" " + word)
		column += 1 + len(word)
	}

	out.WriteString("\n")
}

// camel turns a snake_case name into CamelCase, as platform_families into PlatformFamilies.
func camel(name string) string {
	return strings.TrimSuffix(paramsTypeName(name), "Params")
}
