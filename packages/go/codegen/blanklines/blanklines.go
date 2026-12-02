// Package blanklines checks Go source against the package's blank-line rule, which gofmt leaves to the author, and
// repairs it:
//
//   - a statement of three or more lines is followed by a blank line when another statement follows it, except an if
//     that checks a value the statement just assigned, such as `if err != nil`, which sits right under it
//   - a loop has a blank line before it unless it opens its block, and after it unless it closes its block
//
// Generated files are skipped.
package blanklines

import (
	"go/ast"
	"go/format"
	"go/parser"
	"go/token"
	"slices"
	"strings"
)

// Rules a finding can break.
const (
	AfterLongStatement = "a statement of three or more lines needs a blank line after it"
	AroundLoop         = "a loop needs a blank line before and after it"
)

// Finding is one place that breaks the rule.
type Finding struct {
	// Line is the line that needs a blank line above it.
	Line int
	// Rule is the rule it breaks.
	Rule string
}

// Check returns every finding in a file's source, in line order, or nothing for a generated file.
func Check(src []byte) ([]Finding, error) {
	files := token.NewFileSet()

	file, err := parser.ParseFile(files, "", src, parser.ParseComments|parser.SkipObjectResolution)
	if err != nil {
		return nil, err
	}

	if ast.IsGenerated(file) {
		return nil, nil
	}

	lines := strings.Split(string(src), "\n")

	var findings []Finding

	ast.Inspect(file, func(node ast.Node) bool {
		if list := statements(node); list != nil {
			findings = append(findings, checkList(files, file, lines, list)...)
		}

		return true
	})

	slices.SortFunc(findings, func(a, b Finding) int { return a.Line - b.Line })

	return slices.CompactFunc(findings, func(a, b Finding) bool { return a.Line == b.Line }), nil
}

// Fix inserts the blank line each finding asks for and formats the result.
func Fix(src []byte) ([]byte, error) {
	findings, err := Check(src)
	if err != nil || len(findings) == 0 {
		return src, err
	}

	lines := strings.Split(string(src), "\n")

	for _, finding := range slices.Backward(findings) {
		lines = slices.Insert(lines, finding.Line-1, "")
	}

	return format.Source([]byte(strings.Join(lines, "\n")))
}

// statements returns the statement list a node holds, or nil for a node that holds none.
func statements(node ast.Node) []ast.Stmt {
	switch node := node.(type) {
	case *ast.BlockStmt:
		return node.List
	case *ast.CaseClause:
		return node.Body
	case *ast.CommClause:
		return node.Body
	default:
		return nil
	}
}

// checkList checks each pair of neighboring statements in one list.
func checkList(files *token.FileSet, file *ast.File, lines []string, list []ast.Stmt) []Finding {
	var findings []Finding

	for i := 1; i < len(list); i++ {
		above, below := list[i-1], list[i]
		aboveStart := files.Position(above.Pos()).Line
		aboveEnd := files.Position(above.End()).Line
		belowStart := firstLine(files, file, above, below)

		if hasBlankLine(lines, aboveEnd, belowStart) {
			continue
		}

		switch {
		case isLoop(above) || isLoop(below):
			findings = append(findings, Finding{Line: belowStart, Rule: AroundLoop})
		case aboveEnd-aboveStart >= 2 && !checksWhatItSet(above, below):
			findings = append(findings, Finding{Line: belowStart, Rule: AfterLongStatement})
		}
	}

	return findings
}

// firstLine is the line below starts on, counting a comment between the two statements as part of below.
func firstLine(files *token.FileSet, file *ast.File, above, below ast.Stmt) int {
	line := files.Position(below.Pos()).Line

	for _, group := range file.Comments {
		if group.Pos() > above.End() && group.End() < below.Pos() {
			line = min(line, files.Position(group.Pos()).Line)
		}
	}

	return line
}

// hasBlankLine reports whether a line strictly between after and before holds only whitespace. Lines count from 1.
func hasBlankLine(lines []string, after, before int) bool {
	for line := after + 1; line < before; line++ {
		if strings.TrimSpace(lines[line-1]) == "" {
			return true
		}
	}

	return false
}

func isLoop(stmt ast.Stmt) bool {
	if labeled, ok := stmt.(*ast.LabeledStmt); ok {
		stmt = labeled.Stmt
	}

	switch stmt.(type) {
	case *ast.ForStmt, *ast.RangeStmt:
		return true
	default:
		return false
	}
}

// checksWhatItSet reports whether below is an if, with no init statement, whose condition reads a name above assigns.
func checksWhatItSet(above, below ast.Stmt) bool {
	check, ok := below.(*ast.IfStmt)
	if !ok || check.Init != nil {
		return false
	}

	assigned := assignedNames(above)
	found := false

	ast.Inspect(check.Cond, func(node ast.Node) bool {
		if ident, ok := node.(*ast.Ident); ok && assigned[ident.Name] {
			found = true
		}

		return !found
	})

	return found
}

// assignedNames are the names an assignment or a var declaration sets.
func assignedNames(stmt ast.Stmt) map[string]bool {
	names := map[string]bool{}

	switch stmt := stmt.(type) {
	case *ast.AssignStmt:
		for _, expr := range stmt.Lhs {
			if ident, ok := expr.(*ast.Ident); ok {
				names[ident.Name] = true
			}
		}

	case *ast.DeclStmt:
		if gen, ok := stmt.Decl.(*ast.GenDecl); ok {
			for _, spec := range gen.Specs {
				if value, ok := spec.(*ast.ValueSpec); ok {
					for _, ident := range value.Names {
						names[ident.Name] = true
					}
				}
			}
		}
	}

	return names
}
