import { describe, expect, it } from "vitest";
import { check, fix } from "../scripts/style.mjs";

function rules(source: string, requireDocs = false): [number, string][] {
	return check(source, "file.ts", { requireDocs }).map((finding) => [finding.line, finding.rule]);
}

describe("style check", () => {
	it("flags dashes and semicolons in comments", () => {
		const source =
			"/** Loads the file \u2014 then parses it */\nconst a = 1;\n\n// Loads it; parses it\nconst b = 2;\n";
		expect(rules(source)).toEqual([
			[1, "dash"],
			[4, "semicolon"],
		]);
	});

	it("ignores punctuation inside code spans and fenced code", () => {
		const source =
			"/**\n * Returns `a; b.` for the caller\n *\n * ```ts\n * const x = 1;\n * ```\n */\nconst a = 1;\n";
		expect(rules(source)).toEqual([]);
	});

	it("flags a period only where a paragraph ends", () => {
		const source =
			"/**\n * First sentence. Second one\n *\n * Ends here.\n */\nconst a = 1;\n\n// Trailing note.\nconst b = 2;\n";
		expect(rules(source)).toEqual([
			[4, "trailing-period"],
			[8, "trailing-period"],
		]);
	});

	it("ends a paragraph before a JSDoc tag", () => {
		const source = "/**\n * Builds it. Then runs it.\n * @param a The input\n */\nfunction b(a: number) {}\n";
		expect(rules(source)).toEqual([[2, "trailing-period"]]);
	});

	it("allows periods between sentences across lines, and an ellipsis", () => {
		const source = "// A sentence that ends on this line.\n// Another that does not\nconst a = 1; // wait...\n";
		expect(rules(source)).toEqual([]);
	});

	it("reads no comment out of a string or template literal", () => {
		const source = 'const a = "// looks like a comment; but is not.";\nconst b = `${a} // nor this.`;\n';
		expect(rules(source)).toEqual([]);
	});

	it("flags references to a plan file or a decision id", () => {
		const source =
			"// Decided in SPEC.md\nconst a = 1;\n// As D12 chose\nconst b = 2;\n// The CD4 pipeline\nconst c = 3;\n";
		expect(rules(source)).toEqual([
			[1, "plan-reference"],
			[3, "plan-reference"],
		]);
	});

	it("flags a statement straight after one of three or more lines", () => {
		const source = "function a() {\n\tconst b = c({\n\t\td: 1,\n\t});\n\te(b);\n}\n";
		expect(rules(source)).toEqual([[5, "blank-after-statement"]]);
	});

	it("flags a class member straight after one of three or more lines, and lets fields sit together", () => {
		const source = "class A {\n\treadonly b = 1;\n\treadonly c = 2;\n\td() {\n\t\treturn 1;\n\t}\n\te() {}\n}\n";
		expect(rules(source)).toEqual([[7, "blank-after-statement"]]);
	});

	it("lets a single line lead into a multi-line statement, and leaves imports together", () => {
		const source =
			'import {\n\ta,\n} from "a";\nimport b from "b";\n\nfunction c() {\n\tconst d = 1;\n\tif (d) {\n\t\ta(d);\n\t}\n}\n';
		expect(rules(source)).toEqual([]);
	});

	it("wants a blank line on both sides of a loop unless it opens or closes its block", () => {
		const source =
			"function a(items: number[]) {\n\tfor (const item of items) b(item);\n\tconst c = 1;\n\twhile (c) b(c);\n}\n\n" +
			"function d(items: number[]) {\n\tconst e = 1;\n\t// every item\n\tfor (const item of items) b(item + e);\n}\n";

		expect(rules(source)).toEqual([
			[3, "blank-around-loop"],
			[4, "blank-around-loop"],
			[9, "blank-around-loop"],
		]);
	});

	it("asks for a doc comment on each exported declaration when docs are required", () => {
		const source =
			"/** Documented */\nexport const a = 1;\n// Not a doc comment\nexport function b() {}\nconst c = 1;\n";
		expect(rules(source, true)).toEqual([[4, "missing-doc"]]);
		expect(rules(source)).toEqual([]);
	});

	it("repairs trailing periods and blank lines, leaving the rest for a person", () => {
		const source =
			"/** Runs it. */\nfunction a() {\n\tconst b = c({\n\t\td: 1,\n\t});\n\te(b); // done; really.\n}\n";
		const fixed = fix(source, "file.ts");
		expect(fixed).toBe(
			"/** Runs it */\nfunction a() {\n\tconst b = c({\n\t\td: 1,\n\t});\n\n\te(b); // done; really\n}\n",
		);

		expect(rules(fixed)).toEqual([[7, "semicolon"]]);
	});

	it("keeps CRLF line endings when it repairs", () => {
		const source = "function a() {\r\n\tconst b = c({\r\n\t\td: 1,\r\n\t});\r\n\te(b);\r\n}\r\n";
		expect(fix(source, "file.ts")).toBe(
			"function a() {\r\n\tconst b = c({\r\n\t\td: 1,\r\n\t});\r\n\r\n\te(b);\r\n}\r\n",
		);
	});
});
