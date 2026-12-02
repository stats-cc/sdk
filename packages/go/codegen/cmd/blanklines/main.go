// Command blanklines checks every Go file under a directory against the blank-line rule in .agents/rules/go-style.md,
// skipping generated files and testdata, and with -fix repairs it.
//
//	go run ./cmd/blanklines ..         exit 1 when any finding remains
//	go run ./cmd/blanklines -fix ..    add the missing blank lines, then check
package main

import (
	"flag"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"

	"github.com/stats-cc/sdk/packages/go/codegen/blanklines"
)

func main() {
	fix := flag.Bool("fix", false, "add the missing blank lines")
	flag.Parse()

	count, err := run(flag.Arg(0), *fix)
	if err != nil {
		fmt.Fprintln(os.Stderr, "error:", err)
		os.Exit(1)
	}

	if count > 0 {
		fmt.Fprintf(os.Stderr, "found %d missing blank lines, run with -fix to add them\n", count)
		os.Exit(1)
	}
}

// run checks, and with fix repairs, every Go file under root, and returns how many findings remain.
func run(root string, fix bool) (int, error) {
	if root == "" {
		root = "."
	}

	count := 0

	err := filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		switch {
		case err != nil:
			return err
		case entry.IsDir() && entry.Name() == "testdata":
			return filepath.SkipDir
		case entry.IsDir() || !strings.HasSuffix(path, ".go"):
			return nil
		}

		findings, err := checkFile(path, fix)

		for _, finding := range findings {
			fmt.Fprintf(os.Stderr, "%s:%d: %s\n", filepath.ToSlash(path), finding.Line, finding.Rule)
		}

		count += len(findings)

		return err
	})

	return count, err
}

// checkFile returns a file's findings, after repairing it with fix.
func checkFile(path string, fix bool) ([]blanklines.Finding, error) {
	src, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}

	if fix {
		fixed, err := blanklines.Fix(src)
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}

		if string(fixed) != string(src) {
			if err := os.WriteFile(path, fixed, 0o644); err != nil {
				return nil, err
			}
		}

		src = fixed
	}

	findings, err := blanklines.Check(src)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}

	return findings, nil
}
