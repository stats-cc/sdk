package statscc_test

import (
	"encoding/json"
	"go/ast"
	"go/importer"
	"go/parser"
	"go/token"
	"go/types"
	"os"
	"reflect"
	"strings"
	"testing"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// slugMap is the part of openapi/slugs.json these tests read.
type slugMap struct {
	Kinds []struct {
		Type   map[string]string `json:"type"`
		Fields []struct {
			Schema   string `json:"schema"`
			Property string `json:"property"`
			Shape    string `json:"shape"`
		} `json:"fields"`
		WebhookFields []struct {
			Event string `json:"event"`
			Path  string `json:"path"`
		} `json:"webhook_fields"`
		Parameters []struct {
			Operation string `json:"operation"`
			Name      string `json:"name"`
			In        string `json:"in"`
		} `json:"parameters"`
	} `json:"kinds"`
}

func TestASlugOfTheWrongKindDoesNotCompile(t *testing.T) {
	cases := map[string]string{
		"a map slug for a rank": `var slug statscc.MapSlug = "club-house"; config.Rank(slug)`,
		"a string variable":     `slug := "v7-gold-ii"; config.Rank(slug)`,
		"a platform for a mode": `var p statscc.PlatformSlug; ` +
			`client.Leaderboards.GetMode(ctx, p, statscc.GetModeLeaderboardParams{})`,
		"a rank field for a map": `var r statscc.RankedSeasonRecordEntity; config.Map(r.Rank)`,
		"a season key for a mode": `var p statscc.FullProfileEntity; ` +
			`for season := range p.RankedSeasonRecords { config.Mode(season) }`,
		"a slug for a plain field": `var s statscc.SeasonSlug; _ = statscc.GetProfileMatchesParams{Before: &s}`,
	}

	accepted := `config.Rank("v7-gold-ii"); var r statscc.RankedSeasonRecordEntity; config.Rank(r.Rank)`
	check := newTypeChecker(t)

	if err := check(accepted); err != nil {
		t.Fatalf("the right kinds do not compile: %v", err)
	}

	for name, body := range cases {
		if err := check(body); err == nil || !strings.Contains(err.Error(), "cannot use") {
			t.Errorf("%s: %v, want a type error: %s", name, err, body)
		}
	}
}

func TestEveryFieldInTheSlugMapHasItsSlugTypeOnEverySchemaThatCarriesIt(t *testing.T) {
	files := token.NewFileSet()

	pkg, err := importer.ForCompiler(files, "source", nil).Import("github.com/stats-cc/sdk/packages/go")
	if err != nil {
		t.Fatal(err)
	}

	schemas := openAPI(t)["components"].(map[string]any)["schemas"].(map[string]any)

	for _, kind := range readSlugMap(t).Kinds {
		for _, field := range kind.Fields {
			for name := range schemas {
				if name != field.Schema && (field.Property == "" || !includes(schemas, name, field.Schema)) {
					continue
				}

				typ := pkg.Scope().Lookup(name).Type()
				if field.Property != "" {
					typ = structField(t, typ, field.Property)
				}

				if got := slugAt(typ, field.Shape); got != kind.Type["go"] {
					t.Errorf("%s.%s holds %s, want %s", name, field.Property, got, kind.Type["go"])
				}
			}
		}
	}
}

func TestEveryWebhookFieldInTheSlugMapHasItsSlugType(t *testing.T) {
	events := map[string]reflect.Type{
		"match.ended":     reflect.TypeFor[statscc.MatchEndedData](),
		"profile.updated": reflect.TypeFor[statscc.ProfileUpdatedData](),
	}

	for _, kind := range readSlugMap(t).Kinds {
		for _, field := range kind.WebhookFields {
			got := fieldType(t, events[field.Event], strings.TrimPrefix(field.Path, "data."))
			if got.Name() != kind.Type["go"] {
				t.Errorf("%s %s is %s, want %s", field.Event, field.Path, got, kind.Type["go"])
			}
		}
	}
}

func TestEveryPathParameterInTheSlugMapHasItsSlugType(t *testing.T) {
	client := statscc.NewClient("scc_test")
	methods := map[string]any{
		"get_profile_by_username":  client.Profiles.GetByUsername,
		"get_mode_leaderboard":     client.Leaderboards.GetMode,
		"get_playlist_leaderboard": client.Leaderboards.GetPlaylist,
	}

	for _, kind := range readSlugMap(t).Kinds {
		for _, parameter := range kind.Parameters {
			if parameter.In != "path" {
				continue
			}

			method, ok := methods[parameter.Operation]
			if !ok {
				t.Errorf("no method checked for %s", parameter.Operation)

				continue
			}

			if got := reflect.TypeOf(method).In(1).Name(); got != kind.Type["go"] {
				t.Errorf("%s %s is %s, want %s", parameter.Operation, parameter.Name, got, kind.Type["go"])
			}
		}
	}
}

// newTypeChecker returns a function that compiles a body inside a function with a client and a cached config in
// scope, and returns the type checker's first error. The package is imported from source once for every body.
func newTypeChecker(t *testing.T) func(body string) error {
	t.Helper()

	files := token.NewFileSet()
	checker := types.Config{Importer: importer.ForCompiler(files, "source", nil)}

	return func(body string) error {
		source := `package check

import (
	"context"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func check(ctx context.Context, client *statscc.Client, config *statscc.SiegeConfig) {
	` + body + `
}
`

		file, err := parser.ParseFile(files, "check.go", source, 0)
		if err != nil {
			t.Fatal(err)
		}

		_, err = checker.Check("check", files, []*ast.File{file}, nil)

		return err
	}
}

func readSlugMap(t *testing.T) slugMap {
	t.Helper()

	text, err := os.ReadFile("../../openapi/slugs.json")
	if err != nil {
		t.Fatal(err)
	}

	var slugs slugMap
	if err := json.Unmarshal(text, &slugs); err != nil {
		t.Fatal(err)
	}

	return slugs
}

// fieldType follows a path of JSON names such as ranks[].rank through a struct type, stepping into slice elements.
func fieldType(t *testing.T, typ reflect.Type, path string) reflect.Type {
	t.Helper()

	for _, name := range strings.Split(path, ".") {
		name = strings.TrimSuffix(name, "[]")
		found := false

		for i := range typ.NumField() {
			field := typ.Field(i)
			if strings.Split(field.Tag.Get("json"), ",")[0] == name {
				typ, found = field.Type, true

				break
			}
		}

		if !found {
			t.Fatalf("%s has no field %s", typ, name)
		}

		if typ.Kind() == reflect.Slice {
			typ = typ.Elem()
		}
	}

	return typ
}

// includes reports whether the schema name includes base through allOf, directly or through another schema.
func includes(schemas map[string]any, name, base string) bool {
	parts, _ := schemas[name].(map[string]any)["allOf"].([]any)

	for _, part := range parts {
		ref, _ := part.(map[string]any)["$ref"].(string)
		if parent, ok := strings.CutPrefix(ref, "#/components/schemas/"); ok &&
			(parent == base || includes(schemas, parent, base)) {
			return true
		}
	}

	return false
}

// structField is the type of the field of a struct type that holds the JSON name property.
func structField(t *testing.T, typ types.Type, property string) types.Type {
	t.Helper()
	fields := typ.Underlying().(*types.Struct)

	for i := range fields.NumFields() {
		if strings.Split(reflect.StructTag(fields.Tag(i)).Get("json"), ",")[0] == property {
			return fields.Field(i).Type()
		}
	}

	t.Fatalf("%s has no field %s", typ, property)

	return nil
}

// slugAt names the type in the place of typ that a slugs.json shape points at, looking through pointers.
func slugAt(typ types.Type, shape string) string {
	deref := func(typ types.Type) types.Type {
		if pointer, ok := typ.(*types.Pointer); ok {
			return pointer.Elem()
		}

		return typ
	}

	typ = deref(typ)

	switch shape {
	case "items":
		typ = typ.Underlying().(*types.Slice).Elem()
	case "keys":
		typ = typ.Underlying().(*types.Map).Key()
	case "values.keys":
		typ = deref(typ.Underlying().(*types.Map).Elem()).Underlying().(*types.Map).Key()
	}

	return types.TypeString(typ, func(*types.Package) string { return "" })
}
