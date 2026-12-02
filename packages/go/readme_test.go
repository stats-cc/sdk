package statscc_test

import (
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

// TestEveryReadmeSnippetCompiles finds each Go block of the README in the body of an example, or in a program under
// internal/examples, so a snippet that stops compiling fails the build.
func TestEveryReadmeSnippetCompiles(t *testing.T) {
	readme := readFile(t, "README.md")
	examples := exampleBodies(t, "example_test.go")

	programs, err := filepath.Glob("internal/examples/*/main.go")
	if err != nil || len(programs) == 0 {
		t.Fatalf("no programs under internal/examples: %v", err)
	}

	for _, program := range programs {
		examples = append(examples, readFile(t, program))
	}

	for _, block := range regexp.MustCompile("(?s)```go\n(.*?)```").FindAllStringSubmatch(readme, -1) {
		snippet := block[1]
		if strings.HasPrefix(snippet, "import ") {
			continue
		}

		found := false

		for _, body := range examples {
			found = found || strings.Contains(body, snippet)
		}

		if !found {
			t.Errorf("no example holds this README snippet:\n%s", snippet)
		}
	}
}

// exampleBodies returns the statements of each Example function, indented one tab less, with a trailing newline.
func exampleBodies(t *testing.T, path string) []string {
	t.Helper()
	source := readFile(t, path)
	files := token.NewFileSet()
	file, err := parser.ParseFile(files, path, source, parser.ParseComments)
	if err != nil {
		t.Fatal(err)
	}

	var bodies []string

	for _, decl := range file.Decls {
		fn, ok := decl.(*ast.FuncDecl)
		if !ok || !strings.HasPrefix(fn.Name.Name, "Example") {
			continue
		}

		start := files.Position(fn.Body.Lbrace).Offset + 1
		end := files.Position(fn.Body.Rbrace).Offset
		var lines []string

		for _, line := range strings.Split(strings.Trim(source[start:end], "\n"), "\n") {
			lines = append(lines, strings.TrimPrefix(line, "\t"))
		}

		bodies = append(bodies, strings.Join(lines, "\n")+"\n")
	}

	return bodies
}

func readFile(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}

	return strings.ReplaceAll(string(data), "\r\n", "\n")
}
