import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import ts from "typescript";

const ROOT = process.cwd();

const UI_FILE = "packages/studio/src/utils/i18n/ui.ts";
const BACKEND_FILE = "packages/studio/src/utils/i18n/backend.ts";
const OVERLAY_LANG_FILES = {
  zh: "packages/overlay-compat/src/lang/zh.ts",
  en: "packages/overlay-compat/src/lang/en.ts",
  ja: "packages/overlay-compat/src/lang/ja.ts",
};

const PLACEHOLDER_RE = /\{([a-zA-Z0-9_]+)\}/g;
const UI_EXACT_RE = /^ui\.[a-z0-9_.-]+$/i;
const UI_PREFIX_RE = /^ui\.[a-z0-9_.-]*$/i;
const BACKEND_EXACT_RE = /i18n\.[a-z0-9_.-]+/gi;
const RUST_BACKEND_FORMAT_PREFIX_RE = /(i18n\.[a-z0-9_.-]+\.)\{/gi;

function walkFiles(dir, predicate, out = []) {
  const absDir = resolve(ROOT, dir);
  if (!existsSync(absDir)) return out;
  for (const entry of readdirSync(absDir, { withFileTypes: true })) {
    if (entry.name === "node_modules" || entry.name === "target" || entry.name === "dist" || entry.name === ".git") {
      continue;
    }
    const rel = join(dir, entry.name);
    if (entry.isDirectory()) {
      walkFiles(rel, predicate, out);
    } else if (predicate(rel)) {
      out.push(rel);
    }
  }
  return out;
}

function getLine(sourceFile, node) {
  return sourceFile.getLineAndCharacterOfPosition(node.getStart(sourceFile)).line + 1;
}

function readPropName(nameNode) {
  if (
    ts.isStringLiteral(nameNode) ||
    ts.isNoSubstitutionTemplateLiteral(nameNode) ||
    ts.isIdentifier(nameNode) ||
    ts.isNumericLiteral(nameNode)
  ) {
    return nameNode.text;
  }
  return null;
}

function readStaticString(expr) {
  if (ts.isStringLiteral(expr) || ts.isNoSubstitutionTemplateLiteral(expr)) {
    return expr.text;
  }
  if (ts.isParenthesizedExpression(expr)) {
    return readStaticString(expr.expression);
  }
  if (ts.isBinaryExpression(expr) && expr.operatorToken.kind === ts.SyntaxKind.PlusToken) {
    const left = readStaticString(expr.left);
    const right = readStaticString(expr.right);
    if (left !== null && right !== null) {
      return left + right;
    }
  }
  return null;
}

function unwrapObjectLiteral(expr) {
  if (!expr) return null;
  if (ts.isObjectLiteralExpression(expr)) return expr;
  if (ts.isAsExpression(expr) || ts.isSatisfiesExpression(expr) || ts.isParenthesizedExpression(expr)) {
    return unwrapObjectLiteral(expr.expression);
  }
  return null;
}

function extractFlatDict(sourceFile, objNode) {
  const entries = new Map();
  const duplicates = [];

  for (const prop of objNode.properties) {
    if (!ts.isPropertyAssignment(prop)) continue;
    const key = readPropName(prop.name);
    if (key === null) continue;
    const line = getLine(sourceFile, prop.name);
    const value = readStaticString(prop.initializer);
    if (entries.has(key)) {
      duplicates.push({ key, line, firstLine: entries.get(key).line });
    } else {
      entries.set(key, { value: value ?? "", line, nonStatic: value === null });
    }
  }

  return { entries, duplicates };
}

function extractNestedDict(sourceFile, objNode, prefix = "", out = { entries: new Map(), duplicates: [] }) {
  for (const prop of objNode.properties) {
    if (!ts.isPropertyAssignment(prop)) continue;
    const part = readPropName(prop.name);
    if (part === null) continue;
    const key = prefix ? `${prefix}.${part}` : part;
    const nestedObj = unwrapObjectLiteral(prop.initializer);
    if (nestedObj) {
      extractNestedDict(sourceFile, nestedObj, key, out);
      continue;
    }
    const line = getLine(sourceFile, prop.name);
    const value = readStaticString(prop.initializer);
    if (out.entries.has(key)) {
      out.duplicates.push({ key, line, firstLine: out.entries.get(key).line });
    } else {
      out.entries.set(key, { value: value ?? "", line, nonStatic: value === null });
    }
  }
  return out;
}

function parseNamedExports(relPath, exportNames) {
  const absPath = resolve(ROOT, relPath);
  const content = readFileSync(absPath, "utf8");
  const sourceFile = ts.createSourceFile(absPath, content, ts.ScriptTarget.Latest, true);
  const result = {};

  for (const stmt of sourceFile.statements) {
    if (!ts.isVariableStatement(stmt)) continue;
    for (const decl of stmt.declarationList.declarations) {
      if (!ts.isIdentifier(decl.name)) continue;
      if (!exportNames.includes(decl.name.text)) continue;
      const obj = unwrapObjectLiteral(decl.initializer);
      if (obj) {
        result[decl.name.text] = extractFlatDict(sourceFile, obj);
      }
    }
  }
  return result;
}

function parseDefaultNestedExport(relPath) {
  const absPath = resolve(ROOT, relPath);
  const content = readFileSync(absPath, "utf8");
  const sourceFile = ts.createSourceFile(absPath, content, ts.ScriptTarget.Latest, true);

  for (const stmt of sourceFile.statements) {
    if (ts.isExportAssignment(stmt)) {
      const obj = unwrapObjectLiteral(stmt.expression);
      if (obj) {
        return extractNestedDict(sourceFile, obj);
      }
    }
  }
  return { entries: new Map(), duplicates: [] };
}

function extractPlaceholders(text) {
  const set = new Set();
  for (const match of text.matchAll(PLACEHOLDER_RE)) {
    set.add(match[1]);
  }
  return [...set].sort();
}

function sameArray(a, b) {
  return a.length === b.length && a.every((v, i) => v === b[i]);
}

function scanTsUsages() {
  const uiExact = new Map();
  const uiPrefixes = new Set();
  const backendExact = new Map();
  const backendPrefixes = new Set();

  const files = walkFiles(
    "packages/studio/src",
    (rel) =>
      (rel.endsWith(".ts") || rel.endsWith(".tsx")) &&
      !rel.startsWith("packages/studio/src/utils/i18n/") &&
      !rel.includes(".test."),
  );

  for (const rel of files) {
    const abs = resolve(ROOT, rel);
    const content = readFileSync(abs, "utf8");
    const sf = ts.createSourceFile(abs, content, ts.ScriptTarget.Latest, true);

    const visit = (node) => {
      if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
        const text = node.text;
        const line = getLine(sf, node);
        if (UI_EXACT_RE.test(text)) {
          if (!uiExact.has(text)) uiExact.set(text, []);
          uiExact.get(text).push(`${rel}:${line}`);
        }
        for (const m of text.matchAll(BACKEND_EXACT_RE)) {
          const key = m[0];
          if (!backendExact.has(key)) backendExact.set(key, []);
          backendExact.get(key).push(`${rel}:${line}`);
        }
      } else if (ts.isTemplateExpression(node)) {
        const head = node.head.text;
        if (UI_PREFIX_RE.test(head) && head.includes(".")) {
          uiPrefixes.add(head);
        }
        for (const m of head.matchAll(BACKEND_EXACT_RE)) {
          backendExact.set(m[0], backendExact.get(m[0]) ?? [`${rel}:${getLine(sf, node)}`]);
        }
        if (/i18n\.[a-z0-9_.-]*\.$/i.test(head)) {
          const m = head.match(/i18n\.[a-z0-9_.-]*\.$/i);
          if (m) backendPrefixes.add(m[0]);
        }
      }
      ts.forEachChild(node, visit);
    };

    visit(sf);
  }

  return { uiExact, uiPrefixes: [...uiPrefixes], backendExact, backendPrefixes: [...backendPrefixes] };
}

function scanRustBackendUsages() {
  const backendExact = new Map();
  const backendPrefixes = new Set();

  const rsFiles = [
    ...walkFiles("crates", (rel) => rel.endsWith(".rs")),
    ...walkFiles("src-tauri", (rel) => rel.endsWith(".rs")),
  ];

  for (const rel of rsFiles) {
    const lines = readFileSync(resolve(ROOT, rel), "utf8").split(/\r?\n/);
    lines.forEach((lineText, idx) => {
      const trimmed = lineText.trim();
      if (trimmed.startsWith("//")) return;
      const lineNo = idx + 1;
      for (const m of lineText.matchAll(RUST_BACKEND_FORMAT_PREFIX_RE)) {
        backendPrefixes.add(m[1]);
      }
      for (const m of lineText.matchAll(BACKEND_EXACT_RE)) {
        const key = m[0].replace(/\.+$/, "");
        if (!key || key === "i18n") continue;
        // Skip prefix-only captures where `{` immediately followed the trailing dot
        if (lineText.includes(`${key}.{`)) continue;
        if (!backendExact.has(key)) backendExact.set(key, []);
        backendExact.get(key).push(`${rel}:${lineNo}`);
      }
    });
  }

  return { backendExact, backendPrefixes: [...backendPrefixes] };
}

function checkPairwiseDict({ name, primaryLabel, secondaryLabel, primary, secondary }) {
  const errors = [];

  for (const d of primary.duplicates) {
    errors.push({
      type: "duplicate_key",
      scope: `${name}:${primaryLabel}`,
      key: d.key,
      detail: `line ${d.line} duplicates line ${d.firstLine}`,
    });
  }
  for (const d of secondary.duplicates) {
    errors.push({
      type: "duplicate_key",
      scope: `${name}:${secondaryLabel}`,
      key: d.key,
      detail: `line ${d.line} duplicates line ${d.firstLine}`,
    });
  }

  for (const [key, entry] of primary.entries) {
    if (!entry.nonStatic && entry.value.trim() === "") {
      errors.push({ type: "empty_value", scope: `${name}:${primaryLabel}`, key, detail: `line ${entry.line}` });
    }
    if (!secondary.entries.has(key)) {
      errors.push({
        type: "missing_translation",
        scope: `${name}:${secondaryLabel}`,
        key,
        detail: `present in ${primaryLabel} (line ${entry.line}), missing in ${secondaryLabel}`,
      });
      continue;
    }
    const secEntry = secondary.entries.get(key);
    if (!secEntry.nonStatic && secEntry.value.trim() === "") {
      errors.push({ type: "empty_value", scope: `${name}:${secondaryLabel}`, key, detail: `line ${secEntry.line}` });
    }
    const pParams = extractPlaceholders(entry.value);
    const sParams = extractPlaceholders(secEntry.value);
    if (!sameArray(pParams, sParams)) {
      errors.push({
        type: "placeholder_mismatch",
        scope: name,
        key,
        detail: `${primaryLabel} {${pParams.join(",")}} vs ${secondaryLabel} {${sParams.join(",")}}`,
      });
    }
  }

  for (const [key, entry] of secondary.entries) {
    if (!primary.entries.has(key)) {
      errors.push({
        type: "extra_translation",
        scope: `${name}:${secondaryLabel}`,
        key,
        detail: `present in ${secondaryLabel} (line ${entry.line}), missing in ${primaryLabel}`,
      });
    }
  }

  return errors;
}

function checkOverlayCompat(langs) {
  const errors = [];
  const names = Object.keys(langs);
  const allKeys = new Set();

  for (const lang of names) {
    for (const d of langs[lang].duplicates) {
      errors.push({
        type: "duplicate_key",
        scope: `overlay-compat:${lang}`,
        key: d.key,
        detail: `line ${d.line} duplicates line ${d.firstLine}`,
      });
    }
    for (const [k, entry] of langs[lang].entries) {
      allKeys.add(k);
      if (!entry.nonStatic && entry.value.trim() === "") {
        errors.push({
          type: "empty_value",
          scope: `overlay-compat:${lang}`,
          key: k,
          detail: `line ${entry.line}`,
        });
      }
    }
  }

  const baseLang = "zh";
  for (const key of [...allKeys].sort()) {
    const missingIn = names.filter((l) => !langs[l].entries.has(key));
    if (missingIn.length > 0) {
      errors.push({
        type: "missing_translation",
        scope: "overlay-compat",
        key,
        detail: `missing in [${missingIn.join(", ")}]`,
      });
      continue;
    }
    const baseParams = extractPlaceholders(langs[baseLang].entries.get(key).value);
    for (const lang of names) {
      if (lang === baseLang) continue;
      const params = extractPlaceholders(langs[lang].entries.get(key).value);
      if (!sameArray(baseParams, params)) {
        errors.push({
          type: "placeholder_mismatch",
          scope: "overlay-compat",
          key,
          detail: `${baseLang} {${baseParams.join(",")}} vs ${lang} {${params.join(",")}}`,
        });
      }
    }
  }

  return errors;
}

function buildReport() {
  const uiExports = parseNamedExports(UI_FILE, ["uiZhCN", "uiEnUS"]);
  const backendExports = parseNamedExports(BACKEND_FILE, ["backendZhCN", "backendEnUS"]);
  const overlayLangs = {
    zh: parseDefaultNestedExport(OVERLAY_LANG_FILES.zh),
    en: parseDefaultNestedExport(OVERLAY_LANG_FILES.en),
    ja: parseDefaultNestedExport(OVERLAY_LANG_FILES.ja),
  };

  const uiZh = uiExports.uiZhCN ?? { entries: new Map(), duplicates: [] };
  const uiEn = uiExports.uiEnUS ?? { entries: new Map(), duplicates: [] };
  const backendZh = backendExports.backendZhCN ?? { entries: new Map(), duplicates: [] };
  const backendEn = backendExports.backendEnUS ?? { entries: new Map(), duplicates: [] };

  const errors = [
    ...checkPairwiseDict({
      name: "ui",
      primaryLabel: "zh-CN",
      secondaryLabel: "en-US",
      primary: uiZh,
      secondary: uiEn,
    }),
    ...checkPairwiseDict({
      name: "backend",
      primaryLabel: "zh-CN",
      secondaryLabel: "en-US",
      primary: backendZh,
      secondary: backendEn,
    }),
    ...checkOverlayCompat(overlayLangs),
  ];

  const tsUsage = scanTsUsages();
  const rsUsage = scanRustBackendUsages();

  // Combine backend references from TS + Rust
  const allBackendUsed = new Map(rsUsage.backendExact);
  for (const [k, locs] of tsUsage.backendExact) {
    if (!allBackendUsed.has(k)) allBackendUsed.set(k, []);
    allBackendUsed.get(k).push(...locs);
  }
  const allBackendPrefixes = [...new Set([...rsUsage.backendPrefixes, ...tsUsage.backendPrefixes])];

  // Missing UI keys (referenced in TS, absent from uiZhCN)
  for (const [key, locs] of [...tsUsage.uiExact.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    if (!uiZh.entries.has(key)) {
      errors.push({
        type: "missing_key_definition",
        scope: "ui",
        key,
        detail: `referenced at ${locs.slice(0, 3).join(", ")}${locs.length > 3 ? ` (+${locs.length - 3} more)` : ""}`,
      });
    }
  }

  // Missing backend keys (referenced in Rust/TS, absent from backendZhCN)
  for (const [key, locs] of [...allBackendUsed.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
    const normalized = key.toLowerCase();
    if (!backendZh.entries.has(key) && !backendZh.entries.has(normalized)) {
      errors.push({
        type: "missing_key_definition",
        scope: "backend",
        key,
        detail: `referenced at ${locs.slice(0, 3).join(", ")}${locs.length > 3 ? ` (+${locs.length - 3} more)` : ""}`,
      });
    }
  }

  const warnings = [];

  for (const [key, entry] of uiZh.entries) {
    const direct = tsUsage.uiExact.has(key);
    const byPrefix = tsUsage.uiPrefixes.some((p) => key.startsWith(p));
    if (!direct && !byPrefix) {
      warnings.push({
        type: "unused_key",
        scope: "ui",
        key,
        detail: `${UI_FILE}:${entry.line}`,
      });
    }
  }

  for (const [key, entry] of backendZh.entries) {
    const direct = allBackendUsed.has(key);
    const byPrefix = allBackendPrefixes.some((p) => key.startsWith(p));
    if (!direct && !byPrefix) {
      warnings.push({
        type: "unused_key",
        scope: "backend",
        key,
        detail: `${BACKEND_FILE}:${entry.line}`,
      });
    }
  }

  return {
    summary: {
      ui: { zhCount: uiZh.entries.size, enCount: uiEn.entries.size, templatePrefixes: tsUsage.uiPrefixes },
      backend: { zhCount: backendZh.entries.size, enCount: backendEn.entries.size, templatePrefixes: allBackendPrefixes },
      overlayCompat: {
        zhCount: overlayLangs.zh.entries.size,
        enCount: overlayLangs.en.entries.size,
        jaCount: overlayLangs.ja.entries.size,
      },
      errorCount: errors.length,
      warningCount: warnings.length,
    },
    errors,
    warnings,
    dicts: { uiZh, uiEn, backendZh, backendEn, overlayLangs },
  };
}

function runLookup(query, dicts) {
  const q = query.toLowerCase();
  const matches = [];

  for (const [key, entry] of dicts.uiZh.entries) {
    const en = dicts.uiEn.entries.get(key);
    if (
      key.toLowerCase().includes(q) ||
      entry.value.toLowerCase().includes(q) ||
      (en?.value.toLowerCase().includes(q) ?? false)
    ) {
      matches.push({
        scope: "ui",
        key,
        lines: `zh:${entry.line} en:${en?.line ?? "-"}`,
        zh: entry.value,
        en: en?.value ?? "<MISSING>",
      });
    }
  }

  for (const [key, entry] of dicts.backendZh.entries) {
    const en = dicts.backendEn.entries.get(key);
    if (
      key.toLowerCase().includes(q) ||
      entry.value.toLowerCase().includes(q) ||
      (en?.value.toLowerCase().includes(q) ?? false)
    ) {
      matches.push({
        scope: "backend",
        key,
        lines: `zh:${entry.line} en:${en?.line ?? "-"}`,
        zh: entry.value,
        en: en?.value ?? "<MISSING>",
      });
    }
  }

  for (const [key, entry] of dicts.overlayLangs.zh.entries) {
    const en = dicts.overlayLangs.en.entries.get(key);
    const ja = dicts.overlayLangs.ja.entries.get(key);
    if (
      key.toLowerCase().includes(q) ||
      entry.value.toLowerCase().includes(q) ||
      (en?.value.toLowerCase().includes(q) ?? false) ||
      (ja?.value.toLowerCase().includes(q) ?? false)
    ) {
      matches.push({
        scope: "overlay-compat",
        key,
        lines: `zh:${entry.line} en:${en?.line ?? "-"} ja:${ja?.line ?? "-"}`,
        zh: entry.value,
        en: en?.value ?? "<MISSING>",
        ja: ja?.value ?? "<MISSING>",
      });
    }
  }

  if (matches.length === 0) {
    console.log(`No i18n keys matching "${query}".`);
    return;
  }

  console.log(`Found ${matches.length} matching i18n entries for "${query}":\n`);
  for (const item of matches) {
    console.log(`[${item.scope}] ${item.key} (${item.lines})`);
    console.log(`  zh: ${item.zh}`);
    console.log(`  en: ${item.en}`);
    if (item.ja !== undefined) {
      console.log(`  ja: ${item.ja}`);
    }
  }
}

function main() {
  const args = process.argv.slice(2);
  const strict = args.includes("--strict");
  const jsonMode = args.includes("--json");
  const lookupIdx = args.indexOf("--lookup");

  const report = buildReport();

  if (lookupIdx !== -1) {
    const query = args[lookupIdx + 1];
    if (!query) {
      console.error("Usage: node scripts/check-i18n.mjs --lookup <query>");
      process.exit(2);
    }
    if (jsonMode) {
      // Keep lookup JSON lightweight
      const q = query.toLowerCase();
      const hits = [];
      for (const [k, v] of report.dicts.uiZh.entries) {
        const en = report.dicts.uiEn.entries.get(k);
        if (k.toLowerCase().includes(q) || v.value.toLowerCase().includes(q) || (en?.value.toLowerCase().includes(q) ?? false)) {
          hits.push({ scope: "ui", key: k, zh: v.value, en: en?.value ?? null, zhLine: v.line, enLine: en?.line ?? null });
        }
      }
      for (const [k, v] of report.dicts.backendZh.entries) {
        const en = report.dicts.backendEn.entries.get(k);
        if (k.toLowerCase().includes(q) || v.value.toLowerCase().includes(q) || (en?.value.toLowerCase().includes(q) ?? false)) {
          hits.push({ scope: "backend", key: k, zh: v.value, en: en?.value ?? null, zhLine: v.line, enLine: en?.line ?? null });
        }
      }
      for (const [k, v] of report.dicts.overlayLangs.zh.entries) {
        const en = report.dicts.overlayLangs.en.entries.get(k);
        const ja = report.dicts.overlayLangs.ja.entries.get(k);
        if (k.toLowerCase().includes(q) || v.value.toLowerCase().includes(q) || (en?.value.toLowerCase().includes(q) ?? false) || (ja?.value.toLowerCase().includes(q) ?? false)) {
          hits.push({ scope: "overlay-compat", key: k, zh: v.value, en: en?.value ?? null, ja: ja?.value ?? null });
        }
      }
      console.log(JSON.stringify({ query, count: hits.length, matches: hits }, null, 2));
    } else {
      runLookup(query, report.dicts);
    }
    return;
  }

  if (jsonMode) {
    console.log(
      JSON.stringify(
        {
          summary: report.summary,
          errors: report.errors,
          warnings: report.warnings,
        },
        null,
        2,
      ),
    );
  } else {
    const { summary, errors, warnings } = report;
    console.log("=== i18n Check Summary ===");
    console.log(
      `UI (${relative(ROOT, UI_FILE)}): zh-CN=${summary.ui.zhCount}, en-US=${summary.ui.enCount} (dynamic prefixes: ${summary.ui.templatePrefixes.length})`,
    );
    console.log(
      `Backend (${relative(ROOT, BACKEND_FILE)}): zh-CN=${summary.backend.zhCount}, en-US=${summary.backend.enCount} (dynamic prefixes: ${summary.backend.templatePrefixes.length})`,
    );
    console.log(
      `Overlay-compat: zh=${summary.overlayCompat.zhCount}, en=${summary.overlayCompat.enCount}, ja=${summary.overlayCompat.jaCount}`,
    );
    console.log(`Errors: ${errors.length} | Warnings (unused): ${warnings.length}`);

    if (errors.length > 0) {
      console.log("\n--- Errors ---");
      for (const err of errors) {
        console.log(`[${err.type}] (${err.scope}) ${err.key} -> ${err.detail}`);
      }
    }

    if (warnings.length > 0) {
      console.log("\n--- Warnings (Unused Keys) ---");
      for (const warn of warnings) {
        console.log(`[${warn.type}] (${warn.scope}) ${warn.key} (${warn.detail})`);
      }
    }
  }

  if (report.errors.length > 0 || (strict && report.warnings.length > 0)) {
    process.exit(1);
  }
}

main();
