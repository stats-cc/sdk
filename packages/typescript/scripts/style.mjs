// @ts-check
// The style rules of .agents/rules/typescript-style.md that no linter covers, read from the TypeScript syntax tree so
// that text inside a string or template literal is never taken for a comment or a statement

import ts from "typescript";

/** @typedef {"dash" | "semicolon" | "trailing-period" | "plan-reference" | "missing-doc" | "blank-after-statement" | "blank-around-loop"} Rule */

/**
 * A style problem at a 1-based line. `fix` is the offset a repair applies at: the period to delete, or the start of
 * the line to put a blank line before
 *
 * @typedef {{ line: number, rule: Rule, fix?: number }} Finding
 */

/** @typedef {{ line: number, text: string, offset: number }} CommentLine */

/** @type {Record<Rule, string>} */
export const MESSAGES = {
	dash: "comment uses an em or en dash, start a new sentence instead",
	semicolon: "comment uses a semicolon, start a new sentence instead",
	"trailing-period": "comment ends with a period",
	"plan-reference": "comment refers to a plan or a decision id, state the reason instead",
	"missing-doc": "exported declaration has no /** */ doc comment",
	"blank-after-statement": "statement or member of three or more lines needs a blank line before the next one",
	"blank-around-loop": "loop needs a blank line on both sides",
};

const PLAN_REFERENCE = /\b(?:SPEC|PLAN)\.md\b|(?<![\w-])D\d+\b/;

/**
 * Finds every style problem in one file's source. `requireDocs` also asks for a doc comment on each exported
 * declaration, which only `src` needs
 *
 * @param {string} text
 * @param {string} fileName
 * @param {{ requireDocs: boolean }} options
 * @returns {Finding[]}
 */
export function check(text, fileName, options) {
	const sourceFile = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
	const findings = [
		...commentRuns(sourceFile).flatMap(checkCommentRun),
		...checkBlankLines(sourceFile),
		...(options.requireDocs ? checkDocs(sourceFile) : []),
	];

	return findings.toSorted((a, b) => a.line - b.line);
}

/**
 * Repairs what can be repaired without judgment: deletes trailing periods and adds the missing blank lines
 *
 * @param {string} text
 * @param {string} fileName
 * @returns {string}
 */
export function fix(text, fileName) {
	const repairs = check(text, fileName, { requireDocs: false })
		.filter((finding) => finding.fix !== undefined)
		.map((finding) => ({ offset: finding.fix ?? 0, remove: finding.rule === "trailing-period" }));

	const unique = [...new Map(repairs.map((repair) => [repair.offset, repair])).values()];
	let output = text;

	for (const repair of unique.toSorted((a, b) => b.offset - a.offset)) {
		output = repair.remove
			? output.slice(0, repair.offset) + output.slice(repair.offset + 1)
			: `${output.slice(0, repair.offset)}${newline(text)}${output.slice(repair.offset)}`;
	}

	return output;
}

/**
 * Every comment in the file, grouped into runs: one block comment, or `//` comments on consecutive lines
 *
 * @param {ts.SourceFile} sourceFile
 * @returns {CommentLine[][]}
 */
function commentRuns(sourceFile) {
	/** @type {CommentLine[][]} */
	const runs = [];
	let previousLineEnd = -2;

	for (const range of commentRanges(sourceFile)) {
		const lines = commentLines(sourceFile, range);
		const first = lines[0];
		const last = runs.at(-1);
		if (
			range.kind === ts.SyntaxKind.SingleLineCommentTrivia &&
			first &&
			last &&
			first.line === previousLineEnd + 1
		) {
			last.push(...lines);
		} else {
			runs.push(lines);
		}

		previousLineEnd = range.kind === ts.SyntaxKind.SingleLineCommentTrivia ? (lines.at(-1)?.line ?? -2) : -2;
	}

	return runs;
}

/**
 * Collects each comment once, from the trivia around every token. JSDoc nodes are skipped, since their positions sit
 * inside the comment they belong to
 *
 * @param {ts.SourceFile} sourceFile
 * @returns {ts.CommentRange[]}
 */
function commentRanges(sourceFile) {
	const { text } = sourceFile;
	/** @type {Map<number, ts.CommentRange>} */
	const ranges = new Map();
	/** @param {ts.CommentRange[] | undefined} found */
	const add = (found) => found?.forEach((range) => ranges.set(range.pos, range));
	/** @param {ts.Node} node */
	const visit = (node) => {
		if (node.kind >= ts.SyntaxKind.FirstJSDocNode && node.kind <= ts.SyntaxKind.LastJSDocNode) return;
		add(ts.getLeadingCommentRanges(text, node.pos));
		add(ts.getTrailingCommentRanges(text, node.end));
		node.getChildren(sourceFile).forEach(visit);
	};

	visit(sourceFile);
	return [...ranges.values()].toSorted((a, b) => a.pos - b.pos);
}

/**
 * Splits a comment into its lines, each without its `//`, `/*` or leading `*` and the space after it
 *
 * @param {ts.SourceFile} sourceFile
 * @param {ts.CommentRange} range
 * @returns {CommentLine[]}
 */
function commentLines(sourceFile, range) {
	const block = range.kind === ts.SyntaxKind.MultiLineCommentTrivia;
	const start = range.pos + 2;
	const body = sourceFile.text.slice(start, block ? range.end - 2 : range.end);
	/** @type {CommentLine[]} */
	const lines = [];
	let offset = start;

	for (const raw of body.split("\n")) {
		const marker = /^\s*\*?\s?/.exec(raw)?.[0] ?? "";
		const text = raw.slice(marker.length).replace(/\r$/, "");
		lines.push({
			line: sourceFile.getLineAndCharacterOfPosition(offset).line + 1,
			text,
			offset: offset + marker.length,
		});

		offset += raw.length + 1;
	}

	return lines;
}

/**
 * Applies the punctuation rules to one run of comment lines. Fenced code and code spans are skipped, a period is a
 * finding only where a paragraph ends, and an ellipsis is allowed
 *
 * @param {CommentLine[]} run
 * @returns {Finding[]}
 */
function checkCommentRun(run) {
	/** @type {Finding[]} */
	const findings = [];
	let inCode = false;

	for (const [index, comment] of run.entries()) {
		const text = comment.text.trim();
		if (text.startsWith("```")) {
			inCode = !inCode;
			continue;
		}

		if (inCode || text === "") continue;
		const prose = text
			.split("`")
			.filter((_, part) => part % 2 === 0)
			.join("");

		if (PLAN_REFERENCE.test(text)) findings.push({ line: comment.line, rule: "plan-reference" });
		if (/[\u2013\u2014]/.test(prose)) findings.push({ line: comment.line, rule: "dash" });
		if (prose.includes(";")) findings.push({ line: comment.line, rule: "semicolon" });
		const next = run[index + 1]?.text.trim();
		const endsParagraph = next === undefined || next === "" || next.startsWith("```") || next.startsWith("@");
		const trimmed = comment.text.trimEnd();
		if (endsParagraph && trimmed.endsWith(".") && !trimmed.endsWith("...")) {
			findings.push({ line: comment.line, rule: "trailing-period", fix: comment.offset + trimmed.length - 1 });
		}
	}

	return findings;
}

/**
 * Flags a statement or class member of three or more lines with another straight after it, and a loop without a blank
 * line on either side, within every list of statements or class members in the file
 *
 * @param {ts.SourceFile} sourceFile
 * @returns {Finding[]}
 */
function checkBlankLines(sourceFile) {
	/** @type {Finding[]} */
	const findings = [];
	/** @param {number} position */
	const lineOf = (position) => sourceFile.getLineAndCharacterOfPosition(position).line;
	/** @param {ts.Node} node */
	const visit = (node) => {
		const statements = siblings(node);

		for (const [index, current] of (statements ?? []).entries()) {
			const next = statements?.[index + 1];
			if (next === undefined) break;
			const nextStart = leadingStart(sourceFile, next);
			if (lineOf(nextStart) - lineOf(current.getEnd()) >= 2) continue;
			const repairAt = sourceFile.getPositionOfLineAndCharacter(lineOf(nextStart), 0);
			const line = lineOf(nextStart) + 1;
			const tall = lineOf(current.getEnd()) - lineOf(current.getStart(sourceFile)) >= 2;
			if (tall && !isImportOrExport(current))
				findings.push({ line, rule: "blank-after-statement", fix: repairAt });
			else if (isLoop(current) || isLoop(next)) findings.push({ line, rule: "blank-around-loop", fix: repairAt });
		}

		ts.forEachChild(node, visit);
	};

	visit(sourceFile);
	return findings;
}

/**
 * The statements a block, a file, a module or a `switch` clause holds, or the members of a class
 *
 * @param {ts.Node} node
 * @returns {readonly ts.Node[] | undefined}
 */
function siblings(node) {
	if (ts.isBlock(node) || ts.isSourceFile(node) || ts.isModuleBlock(node) || ts.isCaseOrDefaultClause(node)) {
		return node.statements;
	}

	return ts.isClassLike(node) ? node.members : undefined;
}

/**
 * Where a statement starts once the comments above it are counted as part of it
 *
 * @param {ts.SourceFile} sourceFile
 * @param {ts.Node} node
 * @returns {number}
 */
function leadingStart(sourceFile, node) {
	return ts.getLeadingCommentRanges(sourceFile.text, node.pos)?.[0]?.pos ?? node.getStart(sourceFile);
}

/** @param {ts.Node} node */
function isLoop(node) {
	return ts.isIterationStatement(node, false);
}

/** @param {ts.Node} node */
function isImportOrExport(node) {
	return ts.isImportDeclaration(node) || ts.isExportDeclaration(node) || ts.isImportEqualsDeclaration(node);
}

/**
 * Flags each exported declaration of a module that has no `/** *\/` doc comment above it
 *
 * @param {ts.SourceFile} sourceFile
 * @returns {Finding[]}
 */
function checkDocs(sourceFile) {
	return sourceFile.statements
		.filter((statement) => isExportedDeclaration(statement) && !hasDocComment(sourceFile, statement))
		.map((statement) => ({
			line: sourceFile.getLineAndCharacterOfPosition(statement.getStart(sourceFile)).line + 1,
			rule: /** @type {const} */ ("missing-doc"),
		}));
}

/** @param {ts.Statement} statement */
function isExportedDeclaration(statement) {
	const declaration =
		ts.isFunctionDeclaration(statement) ||
		ts.isClassDeclaration(statement) ||
		ts.isInterfaceDeclaration(statement) ||
		ts.isTypeAliasDeclaration(statement) ||
		ts.isEnumDeclaration(statement) ||
		ts.isVariableStatement(statement);

	const modifiers = ts.canHaveModifiers(statement) ? ts.getModifiers(statement) : undefined;
	return declaration && (modifiers ?? []).some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword);
}

/**
 * @param {ts.SourceFile} sourceFile
 * @param {ts.Node} node
 */
function hasDocComment(sourceFile, node) {
	const comments = ts.getLeadingCommentRanges(sourceFile.text, node.pos) ?? [];
	return comments.some((range) => sourceFile.text.startsWith("/**", range.pos));
}

/** @param {string} text */
function newline(text) {
	return text.includes("\r\n") ? "\r\n" : "\n";
}
