package main

import (
	"bytes"
	"fmt"
	"go/ast"
	"go/format"
	"go/parser"
	"go/token"
	"maps"
	"reflect"
	"strconv"
	"strings"
)

// addQueryMethods gives every struct with form tags, the <Operation>Params types, a query method that encodes it as
// the API's query string, and rewrites the imports to match. extraStrings names string types declared in another
// file, such as the slug types. A field of a type the method cannot encode fails generation, so a new parameter shape
// is noticed rather than sent wrong.
func addQueryMethods(source []byte, extraStrings map[string]bool) ([]byte, error) {
	files := token.NewFileSet()

	file, err := parser.ParseFile(files, "generated.go", source, parser.ParseComments)
	if err != nil {
		return nil, fmt.Errorf("parsing the generated code: %w", err)
	}

	stringTypes := namedStringTypes(file)
	maps.Copy(stringTypes, extraStrings)

	methods, imports, err := queryMethods(file, stringTypes)
	if err != nil {
		return nil, err
	}

	if bytes.Contains(source, []byte("time.Time")) {
		imports["time"] = true
	}

	var out bytes.Buffer

	out.Write(source[:files.Position(file.Name.End()).Offset])
	out.WriteString(importBlock(imports))
	out.Write(source[importsEnd(files, file):])
	out.Write(methods)

	return format.Source(out.Bytes())
}

// queryMethods writes the query method of every params struct in the file, and returns the imports they need.
func queryMethods(file *ast.File, stringTypes map[string]bool) ([]byte, map[string]bool, error) {
	var methods bytes.Buffer

	imports := map[string]bool{"net/url": true}

	for _, decl := range file.Decls {
		spec, fields := formStruct(decl)
		if spec == nil {
			continue
		}

		fmt.Fprintf(&methods, "\nfunc (p *%s) query() url.Values {\n\tquery := url.Values{}\n", spec.Name.Name)
		fmt.Fprintf(&methods, "\tif p == nil {\n\t\treturn query\n\t}\n")

		for _, field := range fields {
			code, needs, err := encodeField(field, stringTypes)
			if err != nil {
				return nil, nil, fmt.Errorf("%s: %w", spec.Name.Name, err)
			}

			methods.WriteString(code)

			for _, path := range needs {
				imports[path] = true
			}
		}

		methods.WriteString("\treturn query\n}\n")
	}

	return methods.Bytes(), imports, nil
}

// importBlock is the import declaration for the imports used, in a fixed order.
func importBlock(imports map[string]bool) string {
	var block strings.Builder

	block.WriteString("\n\nimport (\n")

	for _, path := range []string{"net/url", "strconv", "time"} {
		if imports[path] {
			fmt.Fprintf(&block, "\t%q\n", path)
		}
	}

	block.WriteString(")\n")

	return block.String()
}

// namedStringTypes are the generated types whose underlying type is string, such as the enums.
func namedStringTypes(file *ast.File) map[string]bool {
	names := map[string]bool{}

	for _, decl := range file.Decls {
		gen, ok := decl.(*ast.GenDecl)
		if !ok || gen.Tok != token.TYPE {
			continue
		}

		for _, spec := range gen.Specs {
			typeSpec := spec.(*ast.TypeSpec)
			if ident, ok := typeSpec.Type.(*ast.Ident); ok && ident.Name == "string" {
				names[typeSpec.Name.Name] = true
			}
		}
	}

	return names
}

// queryField is one field of a params struct: its Go name, its type and the parameter it is sent as.
type queryField struct {
	name      string
	typ       ast.Expr
	parameter string
	omitEmpty bool
}

// formStruct returns a struct type declaration whose fields carry form tags, and those fields.
func formStruct(decl ast.Decl) (*ast.TypeSpec, []queryField) {
	gen, ok := decl.(*ast.GenDecl)
	if !ok || gen.Tok != token.TYPE || len(gen.Specs) != 1 {
		return nil, nil
	}

	spec := gen.Specs[0].(*ast.TypeSpec)
	structType, ok := spec.Type.(*ast.StructType)
	if !ok {
		return nil, nil
	}

	var fields []queryField

	for _, field := range structType.Fields.List {
		if field.Tag == nil || len(field.Names) != 1 {
			continue
		}

		tag, _ := strconv.Unquote(field.Tag.Value)
		form, ok := reflect.StructTag(tag).Lookup("form")
		if !ok {
			continue
		}

		parameter, options, _ := strings.Cut(form, ",")
		fields = append(fields, queryField{
			name:      field.Names[0].Name,
			typ:       field.Type,
			parameter: parameter,
			omitEmpty: options == "omitempty",
		})
	}

	if len(fields) == 0 {
		return nil, nil
	}

	return spec, fields
}

// encodeField returns the statements that add one field to query, and the imports they need. A pointer or a slice is
// left out when nil, and a slice adds its parameter once per item, as the document's default form style has it.
func encodeField(field queryField, stringTypes map[string]bool) (string, []string, error) {
	value := "p." + field.name
	switch typ := field.typ.(type) {
	case *ast.StarExpr:
		text, imports, err := scalar(typ.X, "*"+value, stringTypes)
		if err != nil {
			return "", nil, fmt.Errorf("%s: %w", field.name, err)
		}

		return fmt.Sprintf("\tif %s != nil {\n\t\tquery.Set(%q, %s)\n\t}\n", value, field.parameter, text), imports, nil

	case *ast.ArrayType:
		text, imports, err := scalar(typ.Elt, "item", stringTypes)
		if err != nil {
			return "", nil, fmt.Errorf("%s: %w", field.name, err)
		}

		code := fmt.Sprintf("\tfor _, item := range %s {\n\t\tquery.Add(%q, %s)\n\t}\n", value, field.parameter, text)
		return code, imports, nil

	default:
		text, imports, err := scalar(typ, value, stringTypes)
		if err != nil {
			return "", nil, fmt.Errorf("%s: %w", field.name, err)
		}

		set := fmt.Sprintf("\tquery.Set(%q, %s)\n", field.parameter, text)
		if !field.omitEmpty {
			return set, imports, nil
		}

		if ident, ok := typ.(*ast.Ident); !ok || !stringTypes[ident.Name] {
			return "", nil, fmt.Errorf("%s: an optional field that is neither a pointer nor a string type", field.name)
		}

		return fmt.Sprintf("\tif %s != \"\" {\n\t%s\t}\n", value, set), imports, nil
	}
}

// scalar returns the expression that formats value, of type typ, as query text, and the imports it needs.
func scalar(typ ast.Expr, value string, stringTypes map[string]bool) (string, []string, error) {
	switch typ := typ.(type) {
	case *ast.Ident:
		switch {
		case typ.Name == "string":
			return value, nil, nil
		case stringTypes[typ.Name]:
			return "string(" + value + ")", nil, nil
		case typ.Name == "bool":
			return "strconv.FormatBool(" + value + ")", []string{"strconv"}, nil
		case typ.Name == "int" || typ.Name == "int32" || typ.Name == "int64":
			return "strconv.FormatInt(int64(" + value + "), 10)", []string{"strconv"}, nil
		}

	case *ast.SelectorExpr:
		if pkg, ok := typ.X.(*ast.Ident); ok && pkg.Name == "time" && typ.Sel.Name == "Time" {
			return "(" + value + ").Format(time.RFC3339)", []string{"time"}, nil
		}
	}

	return "", nil, fmt.Errorf("a query parameter of a type the generator does not encode: %#v", typ)
}

// importsEnd is the offset just past the generated file's import declarations.
func importsEnd(files *token.FileSet, file *ast.File) int {
	end := files.Position(file.Name.End()).Offset

	for _, decl := range file.Decls {
		if gen, ok := decl.(*ast.GenDecl); ok && gen.Tok == token.IMPORT {
			end = files.Position(gen.End()).Offset
		}
	}

	return end
}
