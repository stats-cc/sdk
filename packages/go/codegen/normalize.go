package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"
)

const schemaRef = "#/components/schemas/"

// handWritten are the schemas the package defines itself, because a Go type cannot say what they say: a value that is
// a string or an integer.
var handWritten = []string{"PathSegment"}

// droppedKeywords constrain values rather than shape them. The API documents them, and a client that enforced them
// would refuse a response that strays.
var droppedKeywords = []string{
	"minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "minLength", "maxLength", "minItems",
	"maxItems", "pattern", "propertyNames", "examples", "const",
}

// normalize rewrites the 3.1 document into the 3.0 form oapi-codegen reads.
func normalize(document map[string]any) error {
	document["openapi"] = "3.0.3"
	components, _ := document["components"].(map[string]any)
	schemas, _ := components["schemas"].(map[string]any)
	if schemas == nil {
		return errors.New("openapi/siege.json has no components.schemas")
	}

	fillDangling(document, schemas)

	for _, name := range handWritten {
		delete(schemas, name)
	}

	if paths, ok := document["paths"].(map[string]any); ok {
		for _, item := range paths {
			for _, operation := range asMap(item) {
				dropHeaderParameters(asMap(operation))
			}
		}
	}

	var failure error
	walk(document, func(schema map[string]any) {
		if err := normalizeSchema(schema); err != nil && failure == nil {
			failure = err
		}
	})

	return failure
}

// fillDangling adds an empty schema for every reference the document makes but does not define, so one missing
// schema upstream degrades a single type instead of failing generation.
func fillDangling(document, schemas map[string]any) {
	walk(document, func(schema map[string]any) {
		ref, _ := schema["$ref"].(string)
		name, ok := strings.CutPrefix(ref, schemaRef)
		if !ok || slices.Contains(handWritten, name) {
			return
		}

		if _, defined := schemas[name]; !defined {
			fmt.Fprintf(os.Stderr, "warning: %s is referenced but not defined, typed as any\n", name)
			schemas[name] = map[string]any{}
		}
	})
}

// dropHeaderParameters removes header parameters, which the package sets through options of its own, such as
// ConfigParams.Locale for x-locale.
func dropHeaderParameters(operation map[string]any) {
	parameters, ok := operation["parameters"].([]any)
	if !ok {
		return
	}

	kept := parameters[:0]

	for _, parameter := range parameters {
		if asMap(parameter)["in"] != "header" {
			kept = append(kept, parameter)
		}
	}

	operation["parameters"] = kept
}

func normalizeSchema(schema map[string]any) error {
	for _, keyword := range droppedKeywords {
		delete(schema, keyword)
	}

	if ref, ok := schema["$ref"].(string); ok {
		if name, _ := strings.CutPrefix(ref, schemaRef); slices.Contains(handWritten, name) {
			delete(schema, "$ref")
			schema["x-go-type"] = name
		}
	}

	if format, _ := schema["format"].(string); format == "uuid" {
		// Ids stay the strings the API sends, as in every other SDK.
		delete(schema, "format")
	}

	if types, ok := schema["type"].([]any); ok {
		var kept []any

		for _, t := range types {
			if t == "null" {
				schema["nullable"] = true
			} else {
				kept = append(kept, t)
			}
		}

		switch len(kept) {
		case 0:
			delete(schema, "type")
		case 1:
			schema["type"] = kept[0]
		default:
			return fmt.Errorf("a schema has several non-null types %v", kept)
		}
	}

	if variants, ok := schema["oneOf"].([]any); ok {
		if err := normalizeOneOf(schema, variants); err != nil {
			return err
		}
	}

	if schema["type"] == "array" || (schema["additionalProperties"] != nil && schema["properties"] == nil) {
		// A nil slice or map already says the list or map was null or left out.
		schema["x-go-type-skip-optional-pointer"] = true
		delete(schema, "nullable")
	}

	if properties, ok := schema["properties"].(map[string]any); ok {
		required, _ := schema["required"].([]any)
		kept := required[:0]

		for _, name := range required {
			if property := asMap(properties[name.(string)]); property["nullable"] == true && property["$ref"] != nil {
				// A 3.0 $ref ignores `nullable` beside it, so a null object stays decodable only as an optional
				// field, which is a pointer.
				continue
			}

			kept = append(kept, name)
		}

		if required != nil {
			schema["required"] = kept
		}
	}

	return nil
}

// normalizeOneOf rewrites the three shapes of oneOf the document uses, and refuses any other so a new one is noticed.
func normalizeOneOf(schema map[string]any, variants []any) error {
	var nonNull []map[string]any

	for _, variant := range variants {
		v := asMap(variant)
		if v["type"] == "null" {
			schema["nullable"] = true
			continue
		}

		nonNull = append(nonNull, v)
	}

	switch {
	case len(nonNull) == 1 && nonNull[0]["$ref"] != nil:
		// A schema or null: the schema, nullable.
		delete(schema, "oneOf")
		schema["$ref"] = nonNull[0]["$ref"]

	case len(nonNull) == 1 && nonNull[0]["type"] == "object":
		// A tagged union with one variant, such as ExternalBanEntity: that variant, its tag left open so a value the
		// API adds still decodes.
		delete(schema, "oneOf")

		for key, value := range nonNull[0] {
			if key != "description" || schema["description"] == nil {
				schema[key] = value
			}
		}

		for _, property := range asMap(schema["properties"]) {
			delete(asMap(property), "enum")
		}

	case len(nonNull) == 2 && isNumeric(nonNull[0]) && isNumeric(nonNull[1]):
		// An integer or a float, such as LeaderboardValueEntity: a float64, which holds either exactly.
		delete(schema, "oneOf")
		schema["type"] = "number"
		schema["format"] = "double"

	default:
		encoded, _ := json.Marshal(schema)
		return fmt.Errorf("a oneOf of a shape the generator does not know: %.200s", encoded)
	}

	return nil
}

func isNumeric(schema map[string]any) bool {
	return schema["type"] == "integer" || schema["type"] == "number"
}

// walk calls visit on every object in the document that may be a schema, depth first, children before parents. It
// skips the maps keyed by name, such as `properties`, whose keys are not keywords.
func walk(node any, visit func(map[string]any)) {
	walkUnder("", node, visit)
}

func walkUnder(key string, node any, visit func(map[string]any)) {
	switch value := node.(type) {
	case map[string]any:
		for childKey, child := range value {
			walkUnder(childKey, child, visit)
		}

		if !slices.Contains([]string{"properties", "schemas", "paths", "responses", "content", "example"}, key) {
			visit(value)
		}

	case []any:
		for _, child := range value {
			walkUnder(key, child, visit)
		}
	}
}

func asMap(value any) map[string]any {
	m, _ := value.(map[string]any)
	return m
}
