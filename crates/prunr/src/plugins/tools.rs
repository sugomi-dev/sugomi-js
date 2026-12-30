//! Tools described as data: where each keeps its configuration, which keys of it name packages,
//! entries or commands, and which files are its tests. A configuration in JavaScript is also a
//! file the tool loads, so what it imports is used too (the `globals` an `eslint.config.js`
//! imports).
//!
//! A tool is enabled by its package or by one of its configuration files, and with a
//! configuration its own package counts as used: editors and hooks run it without a script.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

/// A tool whose configuration names packages.
pub struct Tool {
    /// The package of the tool.
    pub name: &'static str,
    /// Its configuration files at the package root, in the order the tool looks for them.
    pub configs: &'static [&'static str],
    /// The key of `package.json` that can hold its configuration.
    pub manifest_key: &'static str,
    /// Keys of the configuration, at any depth (`overrides`, `env`), whose values name packages.
    pub keys: &'static [Key],
    /// Globs of its test files (`**/*.stories.*`, `cypress/**`).
    pub tests: &'static [&'static str],
    /// Globs of the test files it finds by convention, with or without a configuration
    /// (Evalite's `**/*.eval.ts`).
    pub conventions: &'static [&'static str],
    /// Keys whose values are its test files, as globs, files or folders relative to the package
    /// (Web Test Runner's `files`).
    pub test_keys: &'static [&'static str],
    /// Globs of the production entries it loads by convention, configured or not (Temporal's
    /// `src/workflows`).
    pub production: &'static [&'static str],
    /// Keys whose values are production entries, relative to the package (tsup's `entry`).
    pub entry_keys: &'static [&'static str],
    /// Keys whose values are commands it runs (Prisma's `seed`); `*` for every value.
    pub command_keys: &'static [&'static str],
    /// Files of commands it runs, one per line (husky's hooks).
    pub command_files: &'static [&'static str],
    /// Keys of a YAML configuration, at any depth, whose value on the same line is a command it
    /// runs (lefthook's `run`).
    pub line_keys: &'static [&'static str],
    /// Packages it loads whenever it is configured (Panda's `postcss`).
    pub uses: &'static [&'static str],
    /// Whether the files the scripts pass to its command are production entries
    /// (`tsdown src/index.ts`).
    pub argument_entries: bool,
}

/// A tool with nothing: each tool fills what it has.
pub(super) const BASE: Tool = Tool {
    name: "",
    configs: &[],
    manifest_key: "",
    keys: &[],
    tests: &[],
    conventions: &[],
    test_keys: &[],
    production: &[],
    entry_keys: &[],
    command_keys: &[],
    command_files: &[],
    line_keys: &[],
    uses: &[],
    argument_entries: false,
};

/// A key of a configuration whose values are package names, maybe in the tool's shorthand.
pub struct Key {
    pub name: &'static str,
    /// The prefix a shorthand expands with (`eslint-config`: `airbnb` is
    /// `eslint-config-airbnb`), and the one it takes in a scope (`preset`: `@babel/env` is
    /// `@babel/preset-env`). Empty for full names.
    pub prefix: &'static str,
    pub scoped_prefix: &'static str,
    /// Whether the packages are the keys of an object (release-it's
    /// `plugins: { "@release-it/bumper": { ... } }`).
    pub object_keys: bool,
    /// Whether the packages are the values of an object, by pattern (Parcel's
    /// `transformers: { "*.svg": ["...", "@parcel/transformer-svg-react"] }`).
    pub object_values: bool,
}

pub(super) const fn key(
    name: &'static str,
    prefix: &'static str,
    scoped_prefix: &'static str,
) -> Key {
    Key {
        name,
        prefix,
        scoped_prefix,
        object_keys: false,
        object_values: false,
    }
}

pub const ESLINT: Tool = Tool {
    name: "eslint",
    configs: &[
        "eslint.config.js",
        "eslint.config.mjs",
        "eslint.config.cjs",
        "eslint.config.ts",
        "eslint.config.mts",
        "eslint.config.cts",
        ".eslintrc.js",
        ".eslintrc.cjs",
        ".eslintrc.yaml",
        ".eslintrc.yml",
        ".eslintrc.json",
        ".eslintrc",
    ],
    manifest_key: "eslintConfig",
    keys: &[
        key("extends", "eslint-config", "eslint-config"),
        key("plugins", "eslint-plugin", "eslint-plugin"),
        key("parser", "", ""),
    ],
    ..BASE
};

pub const PRETTIER: Tool = Tool {
    name: "prettier",
    configs: &[
        ".prettierrc",
        ".prettierrc.json",
        ".prettierrc.yaml",
        ".prettierrc.yml",
        ".prettierrc.json5",
        ".prettierrc.js",
        ".prettierrc.cjs",
        ".prettierrc.mjs",
        ".prettierrc.ts",
        "prettier.config.js",
        "prettier.config.cjs",
        "prettier.config.mjs",
        "prettier.config.ts",
    ],
    manifest_key: "prettier",
    keys: &[key("plugins", "", "")],
    ..BASE
};

pub const BABEL: Tool = Tool {
    name: "@babel/core",
    configs: &[
        "babel.config.js",
        "babel.config.cjs",
        "babel.config.mjs",
        "babel.config.cts",
        "babel.config.json",
        ".babelrc",
        ".babelrc.js",
        ".babelrc.cjs",
        ".babelrc.mjs",
        ".babelrc.json",
    ],
    manifest_key: "babel",
    keys: &[
        key("presets", "babel-preset", "preset"),
        key("plugins", "babel-plugin", "plugin"),
    ],
    ..BASE
};

pub const COMMITLINT: Tool = Tool {
    name: "@commitlint/cli",
    configs: &[
        "commitlint.config.js",
        "commitlint.config.cjs",
        "commitlint.config.mjs",
        "commitlint.config.ts",
        "commitlint.config.cts",
        ".commitlintrc",
        ".commitlintrc.json",
        ".commitlintrc.yaml",
        ".commitlintrc.yml",
        ".commitlintrc.js",
        ".commitlintrc.cjs",
        ".commitlintrc.mjs",
        ".commitlintrc.ts",
    ],
    manifest_key: "commitlint",
    keys: &[
        key("extends", "commitlint-config", "commitlint-config"),
        key("plugins", "commitlint-plugin", "commitlint-plugin"),
    ],
    ..BASE
};

pub const TAILWIND: Tool = Tool {
    name: "tailwindcss",
    configs: &[
        "tailwind.config.js",
        "tailwind.config.cjs",
        "tailwind.config.mjs",
        "tailwind.config.ts",
        "tailwind.config.cts",
        "tailwind.config.mts",
    ],
    ..BASE
};

pub const STORYBOOK: Tool = Tool {
    name: "storybook",
    configs: &[
        ".storybook/main.js",
        ".storybook/main.cjs",
        ".storybook/main.mjs",
        ".storybook/main.ts",
        ".storybook/main.cts",
        ".storybook/main.mts",
        ".storybook/preview.js",
        ".storybook/preview.jsx",
        ".storybook/preview.mjs",
        ".storybook/preview.ts",
        ".storybook/preview.tsx",
    ],
    keys: &[key("addons", "", ""), key("framework", "", "")],
    tests: &["**/*.stories.*"],
    ..BASE
};

pub const CYPRESS: Tool = Tool {
    name: "cypress",
    configs: &[
        "cypress.config.js",
        "cypress.config.cjs",
        "cypress.config.mjs",
        "cypress.config.ts",
        "cypress.config.cts",
        "cypress.config.mts",
    ],
    tests: &["cypress/**", "**/*.cy.*"],
    ..BASE
};

pub const HUSKY: Tool = Tool {
    name: "husky",
    command_files: &[
        ".husky/pre-commit",
        ".husky/prepare-commit-msg",
        ".husky/commit-msg",
        ".husky/post-commit",
        ".husky/pre-push",
        ".husky/pre-rebase",
        ".husky/post-checkout",
        ".husky/post-merge",
        ".husky/post-rewrite",
    ],
    ..BASE
};

pub const LINT_STAGED: Tool = Tool {
    name: "lint-staged",
    configs: &[
        ".lintstagedrc",
        ".lintstagedrc.json",
        ".lintstagedrc.yaml",
        ".lintstagedrc.yml",
        ".lintstagedrc.js",
        ".lintstagedrc.cjs",
        ".lintstagedrc.mjs",
        "lint-staged.config.js",
        "lint-staged.config.cjs",
        "lint-staged.config.mjs",
    ],
    manifest_key: "lint-staged",
    command_keys: &["*"],
    ..BASE
};

pub const PRISMA: Tool = Tool {
    name: "prisma",
    configs: &["prisma.config.ts", "prisma/schema.prisma"],
    manifest_key: "prisma",
    command_keys: &["seed"],
    ..BASE
};

pub const TSUP: Tool = Tool {
    name: "tsup",
    configs: &[
        "tsup.config.ts",
        "tsup.config.cts",
        "tsup.config.mts",
        "tsup.config.js",
        "tsup.config.cjs",
        "tsup.config.mjs",
        "tsup.config.json",
    ],
    manifest_key: "tsup",
    entry_keys: &["entry"],
    ..BASE
};

pub const ROLLUP: Tool = Tool {
    name: "rollup",
    configs: &[
        "rollup.config.js",
        "rollup.config.cjs",
        "rollup.config.mjs",
        "rollup.config.ts",
        "rollup.config.cts",
        "rollup.config.mts",
    ],
    entry_keys: &["input"],
    ..BASE
};

pub const WEBPACK: Tool = Tool {
    name: "webpack",
    configs: &[
        "webpack.config.js",
        "webpack.config.cjs",
        "webpack.config.mjs",
        "webpack.config.ts",
        "webpack.config.cts",
        "webpack.config.mts",
    ],
    keys: &[key("loader", "", ""), key("use", "", "")],
    entry_keys: &["entry"],
    ..BASE
};

pub const RSPACK: Tool = Tool {
    name: "@rspack/cli",
    configs: &[
        "rspack.config.js",
        "rspack.config.cjs",
        "rspack.config.mjs",
        "rspack.config.ts",
        "rspack.config.cts",
        "rspack.config.mts",
    ],
    ..WEBPACK
};

pub const RSBUILD: Tool = Tool {
    name: "@rsbuild/core",
    configs: &[
        "rsbuild.config.js",
        "rsbuild.config.cjs",
        "rsbuild.config.mjs",
        "rsbuild.config.ts",
        "rsbuild.config.cts",
        "rsbuild.config.mts",
    ],
    entry_keys: &["entry"],
    ..BASE
};

pub const WRANGLER: Tool = Tool {
    name: "wrangler",
    configs: &["wrangler.json", "wrangler.jsonc", "wrangler.toml"],
    entry_keys: &["main"],
    ..BASE
};

pub const BIOME: Tool = Tool {
    name: "@biomejs/biome",
    configs: &["biome.json", "biome.jsonc"],
    keys: &[key("extends", "", "")],
    ..BASE
};

pub const OXLINT: Tool = Tool {
    name: "oxlint",
    configs: &[".oxlintrc.json", "oxlint.config.ts"],
    keys: &[key("jsPlugins", "", "")],
    ..BASE
};

pub const STRYKER: Tool = Tool {
    name: "@stryker-mutator/core",
    configs: &[
        "stryker.config.json",
        "stryker.config.js",
        "stryker.config.cjs",
        "stryker.config.mjs",
        "stryker.conf.json",
        "stryker.conf.js",
        "stryker.conf.cjs",
        "stryker.conf.mjs",
        ".stryker.conf.json",
        ".stryker.conf.js",
    ],
    keys: &[key("plugins", "", "")],
    ..BASE
};

pub const C8: Tool = Tool {
    name: "c8",
    configs: &[".c8rc", ".c8rc.json"],
    manifest_key: "c8",
    ..BASE
};

pub const TYPEDOC: Tool = Tool {
    name: "typedoc",
    configs: &[
        "typedoc.json",
        "typedoc.jsonc",
        "typedoc.config.js",
        "typedoc.config.cjs",
        "typedoc.config.mjs",
    ],
    manifest_key: "typedocOptions",
    keys: &[key("plugin", "", "")],
    entry_keys: &["entryPoints"],
    ..BASE
};

pub const CHANGESETS: Tool = Tool {
    name: "@changesets/cli",
    configs: &[".changeset/config.json"],
    keys: &[key("changelog", "", "")],
    ..BASE
};

pub const SEMANTIC_RELEASE: Tool = Tool {
    name: "semantic-release",
    configs: &[
        ".releaserc",
        ".releaserc.json",
        ".releaserc.yaml",
        ".releaserc.yml",
        ".releaserc.js",
        ".releaserc.cjs",
        ".releaserc.mjs",
        "release.config.js",
        "release.config.cjs",
        "release.config.mjs",
    ],
    manifest_key: "release",
    keys: &[key("plugins", "", ""), key("extends", "", "")],
    ..BASE
};

pub const LEFTHOOK: Tool = Tool {
    name: "lefthook",
    configs: &[
        "lefthook.yml",
        "lefthook.yaml",
        ".lefthook.yml",
        ".lefthook.yaml",
    ],
    line_keys: &["run"],
    ..BASE
};

pub const TURBO: Tool = Tool {
    name: "turbo",
    configs: &["turbo.json", "turbo.jsonc"],
    ..BASE
};

pub const LERNA: Tool = Tool {
    name: "lerna",
    configs: &["lerna.json"],
    ..BASE
};

pub const RELEASE_IT: Tool = Tool {
    name: "release-it",
    configs: &[
        ".release-it.json",
        ".release-it.js",
        ".release-it.cjs",
        ".release-it.mjs",
        ".release-it.ts",
        ".release-it.yaml",
        ".release-it.yml",
    ],
    manifest_key: "release-it",
    keys: &[Key {
        object_keys: true,
        ..key("plugins", "", "")
    }],
    command_keys: &["hooks"],
    ..BASE
};

// build tools, bundlers and code generators

/// The given names, then each stem with every JavaScript extension (`bump.config.ts`).
macro_rules! configs {
    ($($name:expr),* ; $($stem:expr),*) => {
        &[
            $($name,)*
            $(
                concat!($stem, ".js"),
                concat!($stem, ".cjs"),
                concat!($stem, ".mjs"),
                concat!($stem, ".ts"),
                concat!($stem, ".cts"),
                concat!($stem, ".mts"),
            )*
        ]
    };
}

/// The files c12 (unjs) loads a configuration named `name` from: `.<name>rc`,
/// `<name>.config.*` and `.config/<name>rc.*`.
macro_rules! c12 {
    ($name:literal) => {
        configs!(
            concat!(".", $name, "rc"),
            concat!(".", $name, "rc.json"),
            concat!(".config/", $name, "rc"),
            concat!(".config/", $name, "rc.json");
            concat!(".", $name, "rc"),
            concat!($name, ".config"),
            concat!(".config/", $name, "rc")
        )
    };
}

/// Parcel's keys that name plugins, as a list or by file pattern.
macro_rules! parcel {
    ($($name:literal),*) => {
        &[$(Key { object_values: true, ..key($name, "", "") }),*]
    };
}

pub const PARCEL: Tool = Tool {
    name: "parcel",
    configs: &[".parcelrc"],
    keys: parcel!(
        "extends",
        "resolvers",
        "transformers",
        "bundler",
        "namers",
        "runtimes",
        "packagers",
        "optimizers",
        "compressors",
        "reporters",
        "validators"
    ),
    ..BASE
};

pub const ROLLDOWN: Tool = Tool {
    name: "rolldown",
    configs: configs!(; "rolldown.config"),
    entry_keys: &["input"],
    ..BASE
};

pub const RSLIB: Tool = Tool {
    name: "@rslib/core",
    configs: configs!(; "rslib.config"),
    entry_keys: &["entry"],
    ..BASE
};

pub const TSDOWN: Tool = Tool {
    name: "tsdown",
    configs: configs!("tsdown.config.json"; "tsdown.config"),
    manifest_key: "tsdown",
    entry_keys: &["entry"],
    argument_entries: true,
    ..BASE
};

pub const SVGO: Tool = Tool {
    name: "svgo",
    configs: &["svgo.config.js", "svgo.config.cjs", "svgo.config.mjs"],
    ..BASE
};

pub const SVGR: Tool = Tool {
    name: "@svgr/cli",
    configs: configs!(
        ".svgrrc",
        ".svgrrc.json",
        ".svgrrc.yaml",
        ".svgrrc.yml",
        ".config/svgrrc",
        ".config/svgrrc.json",
        ".config/svgrrc.yaml",
        ".config/svgrrc.yml";
        ".svgrrc",
        "svgr.config",
        ".config/svgrrc"
    ),
    manifest_key: "svgr",
    keys: &[key("plugins", "", "")],
    ..BASE
};

pub const PURGECSS: Tool = Tool {
    name: "purgecss",
    configs: &["purgecss.config.js"],
    ..BASE
};

pub const PANDA: Tool = Tool {
    name: "@pandacss/dev",
    configs: configs!(; "panda.config"),
    keys: &[key("presets", "", "")],
    uses: &["postcss"],
    ..BASE
};

pub const BUMPP: Tool = Tool {
    name: "bumpp",
    configs: c12!("bump"),
    ..BASE
};

pub const CHANGELOGEN: Tool = Tool {
    name: "changelogen",
    configs: c12!("changelog"),
    ..BASE
};

pub const CHANGELOGITHUB: Tool = Tool {
    name: "changelogithub",
    configs: c12!("changelogithub"),
    ..BASE
};

pub const OPENAPI_TS: Tool = Tool {
    name: "@hey-api/openapi-ts",
    configs: c12!("openapi-ts"),
    ..BASE
};

pub const PLOP: Tool = Tool {
    name: "plop",
    configs: &["plopfile.js", "plopfile.cjs", "plopfile.mjs", "plopfile.ts"],
    ..BASE
};

pub const CREATE_TYPESCRIPT_APP: Tool = Tool {
    name: "create-typescript-app",
    configs: &[
        "create-typescript-app.config.js",
        "create-typescript-app.config.cjs",
        "create-typescript-app.config.mjs",
        "create-typescript-app.config.ts",
    ],
    ..BASE
};

pub const ORVAL: Tool = Tool {
    name: "orval",
    configs: &[
        "orval.config.js",
        "orval.config.mjs",
        "orval.config.ts",
        "orval.config.mts",
    ],
    // A mutator's `path` and an input's `transformer`: code the generated client loads.
    entry_keys: &["path", "transformer"],
    ..BASE
};

pub const KYSELY_CODEGEN: Tool = Tool {
    name: "kysely-codegen",
    configs: &[
        ".kysely-codegenrc.js",
        ".kysely-codegenrc.ts",
        ".kysely-codegenrc.cjs",
        ".config/kysely-codegenrc.js",
        ".config/kysely-codegenrc.ts",
        ".config/kysely-codegenrc.cjs",
        "kysely-codegen.config.js",
        "kysely-codegen.config.ts",
        "kysely-codegen.config.cjs",
    ],
    ..BASE
};

pub const I18NEXT_PARSER: Tool = Tool {
    name: "i18next-parser",
    configs: &[
        "i18next-parser.config.js",
        "i18next-parser.config.mjs",
        "i18next-parser.config.json",
        "i18next-parser.config.ts",
        "i18next-parser.config.yaml",
        "i18next-parser.config.yml",
    ],
    ..BASE
};

pub const LINGUI: Tool = Tool {
    name: "@lingui/cli",
    configs: &[
        "lingui.config.js",
        "lingui.config.cjs",
        "lingui.config.ts",
        "lingui.config.mjs",
        ".linguirc.js",
        ".linguirc.ts",
    ],
    ..BASE
};

// React, mobile, Astro and documentation sites

pub const EXPRESSIVE_CODE: Tool = Tool {
    name: "astro-expressive-code",
    configs: &[
        "ec.config.mjs",
        "ec.config.js",
        "ec.config.cjs",
        "ec.config.ts",
    ],
    ..BASE
};

pub const LUNARIA: Tool = Tool {
    name: "@lunariajs/core",
    configs: &["lunaria.config.json"],
    entry_keys: &["location", "renderer", "customCss", "inline"],
    ..BASE
};

// test runners, linters and checks

/// The files where cosmiconfig looks for the configuration of `name`: `.namerc` (JSON or YAML),
/// `.namerc.json` and the like, `name.config.js` and the like, also in `.config/`.
macro_rules! cosmiconfig {
    ($name:literal) => {
        &[
            concat!(".", $name, "rc"),
            concat!(".", $name, "rc.json"),
            concat!(".", $name, "rc.yaml"),
            concat!(".", $name, "rc.yml"),
            concat!(".", $name, "rc.js"),
            concat!(".", $name, "rc.ts"),
            concat!(".", $name, "rc.cjs"),
            concat!(".", $name, "rc.mjs"),
            concat!($name, ".config.js"),
            concat!($name, ".config.ts"),
            concat!($name, ".config.cjs"),
            concat!($name, ".config.mjs"),
            concat!(".config/", $name, "rc"),
            concat!(".config/", $name, "rc.json"),
            concat!(".config/", $name, "rc.yaml"),
            concat!(".config/", $name, "rc.yml"),
            concat!(".config/", $name, "rc.js"),
            concat!(".config/", $name, "rc.ts"),
            concat!(".config/", $name, "rc.cjs"),
            concat!(".config/", $name, "rc.mjs"),
        ]
    };
}

pub const EVALITE: Tool = Tool {
    name: "evalite",
    configs: &[
        "evalite.config.ts",
        "evalite.config.mts",
        "evalite.config.js",
        "evalite.config.mjs",
    ],
    keys: &[key("setupFiles", "", "")],
    conventions: &["**/*.eval.ts", "**/*.eval.mts"],
    ..BASE
};

pub const WEB_TEST_RUNNER: Tool = Tool {
    name: "@web/test-runner",
    configs: &[
        "web-test-runner.config.js",
        "web-test-runner.config.cjs",
        "web-test-runner.config.mjs",
    ],
    test_keys: &["files"],
    ..BASE
};

pub const LOST_PIXEL: Tool = Tool {
    name: "lost-pixel",
    configs: &["lostpixel.config.js", "lostpixel.config.ts"],
    ..BASE
};

pub const LADLE: Tool = Tool {
    name: "@ladle/react",
    configs: &[".ladle/config.mjs", ".ladle/config.js", ".ladle/config.ts"],
    conventions: &[
        "src/**/*.stories.{js,jsx,ts,tsx,mdx}",
        ".ladle/components.{js,jsx,ts,tsx}",
    ],
    test_keys: &["stories"],
    ..BASE
};

pub const DANGER: Tool = Tool {
    name: "danger",
    configs: &[
        "dangerfile.js",
        "dangerfile.cjs",
        "dangerfile.mjs",
        "dangerfile.ts",
        "dangerfile.mts",
        "Dangerfile.js",
        "Dangerfile.mjs",
        "Dangerfile.ts",
        "Dangerfile.mts",
    ],
    ..BASE
};

pub const DEPENDENCY_CRUISER: Tool = Tool {
    name: "dependency-cruiser",
    configs: &[
        ".dependency-cruiser.js",
        ".dependency-cruiser.cjs",
        ".dependency-cruiser.mjs",
        ".dependency-cruiser.json",
    ],
    ..BASE
};

pub const CSPELL: Tool = Tool {
    name: "cspell",
    configs: &[
        "cspell.json",
        "cSpell.json",
        ".cspell.json",
        ".cSpell.json",
        "cspell.jsonc",
        ".cspell.jsonc",
        "cspell.yaml",
        ".cspell.yaml",
        "cspell.yml",
        ".cspell.yml",
        "cspell.config.json",
        "cspell.config.jsonc",
        "cspell.config.yaml",
        "cspell.config.yml",
        "cspell.config.js",
        "cspell.config.cjs",
        "cspell.config.mjs",
        "cspell.config.ts",
        ".vscode/cspell.json",
        ".vscode/cSpell.json",
        ".vscode/.cspell.json",
        ".config/cspell.json",
        ".config/.cspell.json",
        ".config/cspell.config.json",
        ".config/cspell.config.yaml",
        ".config/cspell.config.js",
    ],
    manifest_key: "cspell",
    keys: &[key("import", "", "")],
    ..BASE
};

pub const MARKDOWNLINT: Tool = Tool {
    name: "markdownlint-cli",
    configs: &[
        ".markdownlint.json",
        ".markdownlint.jsonc",
        ".markdownlint.yaml",
        ".markdownlint.yml",
        ".markdownlint.cjs",
        ".markdownlint.mjs",
    ],
    keys: &[
        key("extends", "", ""),
        key("customRules", "", ""),
        key("markdownItPlugins", "", ""),
        key("outputFormatters", "", ""),
    ],
    ..BASE
};

pub const MARKDOWNLINT_CLI2: Tool = Tool {
    name: "markdownlint-cli2",
    configs: &[
        ".markdownlint-cli2.jsonc",
        ".markdownlint-cli2.yaml",
        ".markdownlint-cli2.cjs",
        ".markdownlint-cli2.mjs",
    ],
    ..MARKDOWNLINT
};

/// remark and mdxlint load the plugin `x` as `remark-x`.
const REMARK_PLUGINS: Key = key("plugins", "remark", "remark");

pub const MDXLINT: Tool = Tool {
    name: "mdxlint",
    configs: &[
        ".mdxlintrc",
        ".mdxlintrc.json",
        ".mdxlintrc.js",
        ".mdxlintrc.cjs",
        ".mdxlintrc.mjs",
        ".mdxlintrc.yml",
        ".mdxlintrc.yaml",
    ],
    manifest_key: "mdxlint",
    keys: &[REMARK_PLUGINS],
    ..BASE
};

pub const REMARK: Tool = Tool {
    name: "remark-cli",
    configs: &[
        ".remarkrc",
        ".remarkrc.json",
        ".remarkrc.js",
        ".remarkrc.cjs",
        ".remarkrc.mjs",
        ".remarkrc.yml",
        ".remarkrc.yaml",
    ],
    manifest_key: "remarkConfig",
    keys: &[REMARK_PLUGINS],
    ..BASE
};

pub const TEXTLINT: Tool = Tool {
    name: "textlint",
    configs: &[
        ".textlintrc",
        ".textlintrc.json",
        ".textlintrc.yaml",
        ".textlintrc.yml",
        ".textlintrc.js",
        ".textlintrc.cjs",
    ],
    manifest_key: "textlint",
    keys: &[
        Key {
            object_keys: true,
            ..key("rules", "textlint-rule", "textlint-rule")
        },
        Key {
            object_keys: true,
            ..key("filters", "textlint-filter-rule", "textlint-filter-rule")
        },
        Key {
            object_keys: true,
            ..key("plugins", "textlint-plugin", "textlint-plugin")
        },
    ],
    ..BASE
};

pub const STYLELINT: Tool = Tool {
    name: "stylelint",
    configs: cosmiconfig!("stylelint"),
    manifest_key: "stylelint",
    keys: &[
        key("extends", "", ""),
        key("plugins", "", ""),
        key("customSyntax", "", ""),
    ],
    ..BASE
};

pub const LINTHTML: Tool = Tool {
    name: "@linthtml/linthtml",
    configs: cosmiconfig!("linthtml"),
    manifest_key: "linthtmlConfig",
    keys: &[key("extends", "", ""), key("plugins", "", "")],
    ..BASE
};

pub const EMBER_TEMPLATE_LINT: Tool = Tool {
    name: "ember-template-lint",
    configs: &[
        ".template-lintrc.js",
        ".template-lintrc.cjs",
        ".template-lintrc.mjs",
    ],
    keys: &[key("plugins", "", "")],
    ..BASE
};

pub const LOCKFILE_LINT: Tool = Tool {
    name: "lockfile-lint",
    configs: cosmiconfig!("lockfile-lint"),
    manifest_key: "lockfile-lint",
    ..BASE
};

pub const NPM_PACKAGE_JSON_LINT: Tool = Tool {
    name: "npm-package-json-lint",
    configs: cosmiconfig!("npmpackagejsonlint"),
    manifest_key: "npmpackagejsonlint",
    keys: &[key("extends", "", "")],
    ..BASE
};

pub const SYNCPACK: Tool = Tool {
    name: "syncpack",
    configs: cosmiconfig!("syncpack"),
    manifest_key: "syncpack",
    ..BASE
};

pub const XO: Tool = Tool {
    name: "xo",
    configs: &[
        ".xo-config",
        ".xo-config.json",
        ".xo-config.js",
        ".xo-config.cjs",
        "xo.config.js",
        "xo.config.cjs",
        "xo.config.mjs",
        "xo.config.ts",
        "xo.config.cts",
        "xo.config.mts",
    ],
    manifest_key: "xo",
    ..ESLINT
};

pub const RSLINT: Tool = Tool {
    name: "@rslint/core",
    configs: &[
        "rslint.config.js",
        "rslint.config.mjs",
        "rslint.config.ts",
        "rslint.config.mts",
        "rslint.json",
        "rslint.jsonc",
    ],
    ..BASE
};

pub const OXFMT: Tool = Tool {
    name: "oxfmt",
    configs: &[
        ".oxfmtrc.json",
        ".oxfmtrc.jsonc",
        "oxfmt.config.ts",
        "oxfmt.config.mts",
    ],
    ..BASE
};

// scripts, runners and hooks

pub const NODE_MODULES_INSPECTOR: Tool = Tool {
    name: "node-modules-inspector",
    configs: &[
        "node-modules-inspector.config.ts",
        "node-modules-inspector.config.mts",
        "node-modules-inspector.config.cts",
        "node-modules-inspector.config.js",
        "node-modules-inspector.config.mjs",
        "node-modules-inspector.config.cjs",
        "node-modules-inspector.config.json",
    ],
    ..BASE
};

pub const WIREIT: Tool = Tool {
    name: "wireit",
    manifest_key: "wireit",
    command_keys: &["command"],
    ..BASE
};

pub const SIMPLE_GIT_HOOKS: Tool = Tool {
    name: "simple-git-hooks",
    configs: &[
        ".simple-git-hooks.cjs",
        ".simple-git-hooks.js",
        ".simple-git-hooks.mjs",
        ".simple-git-hooks.json",
        "simple-git-hooks.cjs",
        "simple-git-hooks.js",
        "simple-git-hooks.mjs",
        "simple-git-hooks.json",
    ],
    manifest_key: "simple-git-hooks",
    command_keys: &["*"],
    ..BASE
};

pub const YORKIE: Tool = Tool {
    name: "yorkie",
    manifest_key: "gitHooks",
    command_keys: &["*"],
    ..BASE
};

pub const NANO_STAGED: Tool = Tool {
    name: "nano-staged",
    configs: &[
        ".nano-staged.js",
        ".nano-staged.cjs",
        ".nano-staged.mjs",
        ".nano-staged.json",
        "nano-staged.js",
        "nano-staged.cjs",
        "nano-staged.mjs",
        "nano-staged.json",
        ".nanostagedrc",
    ],
    manifest_key: "nano-staged",
    command_keys: &["*"],
    ..BASE
};

// platforms, backends and services

pub const VERCEL: Tool = Tool {
    name: "@vercel/config",
    configs: &[
        "vercel.ts",
        "vercel.mts",
        "vercel.js",
        "vercel.mjs",
        "vercel.cjs",
    ],
    ..BASE
};

pub const HARDHAT: Tool = Tool {
    name: "hardhat",
    configs: &[
        "hardhat.config.js",
        "hardhat.config.cjs",
        "hardhat.config.mjs",
        "hardhat.config.ts",
        "hardhat.config.cts",
        "hardhat.config.mts",
    ],
    ..BASE
};

pub const SANITY: Tool = Tool {
    name: "sanity",
    configs: &[
        "sanity.cli.ts",
        "sanity.cli.js",
        "sanity.blueprint.ts",
        "sanity.blueprint.js",
        "sanity.blueprint.json",
    ],
    // The studio is built from its configuration.
    production: &["sanity.config.{js,jsx,ts,tsx}"],
    ..BASE
};

pub const TAURI: Tool = Tool {
    name: "@tauri-apps/cli",
    configs: &[
        "src-tauri/tauri.conf.json",
        "src-tauri/tauri.conf.json5",
        "src-tauri/tauri.macos.conf.json",
        "src-tauri/tauri.linux.conf.json",
        "src-tauri/tauri.windows.conf.json",
        "src-tauri/tauri.android.conf.json",
        "src-tauri/tauri.ios.conf.json",
        "tauri.conf.json",
        "tauri.conf.json5",
    ],
    command_keys: &[
        "beforeDevCommand",
        "beforeBuildCommand",
        "beforeBundleCommand",
        "before-dev-command",
        "before-build-command",
        "before-bundle-command",
    ],
    ..BASE
};

pub const TEMPORAL: Tool = Tool {
    name: "@temporalio/worker",
    production: &[
        "src/workflows.{js,cjs,mjs,ts,cts,mts}",
        "src/workflows/index.{js,cjs,mjs,ts,cts,mts}",
    ],
    ..BASE
};

pub const MASTRA: Tool = Tool {
    name: "mastra",
    production: &[
        "src/mastra/index.{js,ts}",
        "src/mastra/{storage,observability,logger,server,studio}.{js,ts,mjs,mts}",
        "src/mastra/workflows/*.{js,ts}",
        "src/mastra/tools/**/*.{js,ts}",
        "src/mastra/agents/*/{config,instructions,memory,workspace}.{js,ts}",
        "src/mastra/agents/*/subagents/*/{config,instructions,memory,workspace}.{js,ts}",
        "src/mastra/agents/*/{tools,scorers,skills,processors/input,processors/output}/*.{js,ts}",
        "src/mastra/agents/*/subagents/*/{tools,scorers,skills,processors/input,processors/output}/*.{js,ts}",
        "src/mastra/agents/*/tools/**/*.{js,ts}",
        "src/mastra/agents/*/schedules/**/*.{js,ts}",
        "src/mastra/agents/*/subagents/*/schedules/**/*.{js,ts}",
    ],
    ..BASE
};

pub const FLUE: Tool = Tool {
    name: "@flue/runtime",
    configs: &[
        "flue.config.ts",
        "flue.config.mts",
        "flue.config.mjs",
        "flue.config.js",
        "flue.config.cjs",
        "flue.config.cts",
    ],
    production: &[
        "{app,db,cloudflare}.{ts,mts,js,mjs}",
        "src/{app,db,cloudflare}.{ts,mts,js,mjs}",
        "{agent,agents/*,agents/*/agent}.{ts,mts,js,mjs}",
        "src/{agent,agents/*,agents/*/agent}.{ts,mts,js,mjs}",
    ],
    entry_keys: &["app", "db", "cloudflare", "agents"],
    ..BASE
};

impl Tool {
    fn configured(&self, context: &Context) -> bool {
        !context.manifest[self.manifest_key].is_null()
            || self
                .configs
                .iter()
                .chain(self.command_files)
                .any(|name| context.root.join(name).is_file())
    }
}

impl Plugin for Tool {
    fn name(&self) -> &'static str {
        self.name
    }

    fn enabled(&self, context: &Context) -> bool {
        context.declared.contains(self.name) || self.configured(context)
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        if self.argument_entries {
            for arguments in context.arguments(self.name) {
                contribution.entry_arguments(context.root, &arguments);
            }
        }
        contribution
            .tests
            .extend(self.conventions.iter().map(|glob| glob.to_string()));
        contribution
            .production
            .extend(self.production.iter().map(|glob| glob.to_string()));
        if !self.configured(context) {
            return;
        }
        contribution.packages.insert(self.name.to_string());
        contribution
            .packages
            .extend(self.uses.iter().map(|name| name.to_string()));
        contribution
            .tests
            .extend(self.tests.iter().map(|glob| glob.to_string()));
        for name in self.command_files {
            let source = std::fs::read_to_string(context.root.join(name)).unwrap_or_default();
            contribution.scripts.extend(shell_commands(&source));
        }
        for name in self.configs.iter().filter(|_| !self.line_keys.is_empty()) {
            let source = std::fs::read_to_string(context.root.join(name)).unwrap_or_default();
            contribution
                .scripts
                .extend(line_values(&source, self.line_keys));
        }
        let mut configs = vec![context.manifest[self.manifest_key].clone()];
        for name in self.configs {
            configs.extend(load(context.root, name, contribution));
        }
        for config in &configs {
            self.uses(config, context, contribution);
        }
    }
}

impl Tool {
    /// The packages a configuration names: a string is a shared configuration; in an object,
    /// the values of the tool's keys, at any depth.
    fn uses(&self, config: &Value, context: &Context, contribution: &mut Contribution) {
        match config {
            Value::String(name) => {
                contribution.packages.extend(expand(name, &FULL, context));
            }
            Value::Array(items) => {
                for item in items {
                    self.uses_in(item, context, contribution);
                }
            }
            config => self.uses_in(config, context, contribution),
        }
    }

    fn uses_in(&self, config: &Value, context: &Context, contribution: &mut Contribution) {
        match config {
            Value::Object(object) => {
                for (name, value) in object {
                    if let Some(key) = self.keys.iter().find(|key| key.name == name) {
                        let items = match (key.object_keys, key.object_values, value) {
                            (true, _, Value::Object(object)) => {
                                object.keys().map(String::as_str).collect()
                            }
                            (_, true, Value::Object(object)) => {
                                object.values().flat_map(named).collect()
                            }
                            _ => named(value),
                        };
                        for item in items {
                            // A relative path is a file the tool loads.
                            if item.starts_with("./") || item.starts_with("../") {
                                contribution.files.push(item.to_string());
                            }
                            contribution.packages.extend(expand(item, key, context));
                        }
                    }
                    if self.entry_keys.contains(&name.as_str()) {
                        contribution
                            .production
                            .extend(strings(value).into_iter().flat_map(entry));
                    }
                    if self.test_keys.contains(&name.as_str()) {
                        let paths = strings(value)
                            .into_iter()
                            .filter(|path| !path.starts_with('!'));
                        contribution
                            .tests
                            .extend(paths.map(|path| test_path(context.root, path)));
                    }
                    if self
                        .command_keys
                        .iter()
                        .any(|key| *key == "*" || key == name)
                    {
                        let commands = strings(value).into_iter().map(str::to_string);
                        contribution.scripts.extend(commands);
                    }
                    self.uses_in(value, context, contribution);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.uses_in(item, context, contribution);
                }
            }
            _ => {}
        }
    }
}

/// The commands of a shell script: its lines but the shebang, comments, and the files it
/// sources (husky 8's `. "$(dirname -- "$0")/_/husky.sh"`).
pub(super) fn shell_commands(source: &str) -> Vec<String> {
    let commands = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with(". "));
    commands.map(str::to_string).collect()
}

/// The names in a value: a name, a `[name, options]` pair, an object with a `name`
/// (`{ name: "@storybook/react-vite", options }`) or, before it, a `specifier` (oxlint's
/// `{ name: "short", specifier: "eslint-plugin-long" }`), or a list of them.
fn named(value: &Value) -> Vec<&str> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        value => vec![value],
    };
    items
        .into_iter()
        .filter_map(|item| match item {
            Value::Object(object) => object.get("specifier").or(object.get("name"))?.as_str(),
            item => names(item).first().copied(),
        })
        .collect()
}

/// The top-level `key = value` pairs of a TOML source, before its first `[table]`, as strings.
fn toml(source: &str) -> Value {
    let pairs = source
        .lines()
        .map(|line| line.split(" #").next().unwrap_or_default().trim())
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| {
            let value = value.trim().trim_matches(['"', '\'']).to_string();
            (key.trim().to_string(), Value::String(value))
        });
    Value::Object(pairs.collect())
}

/// The values the lines of a YAML source give `keys`, at any depth (`run: eslint .`), unquoted.
fn line_values(source: &str, keys: &[&str]) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| line.trim().split_once(':'))
        .filter(|(key, _)| keys.contains(key))
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

/// The values `keys` take in a YAML source, at any depth: the scalar on the key's line
/// (`handler: src/a.main`), the items of a flow list (`plugins: [a, b]`) or those of a block list
/// under it (`- serverless-offline`; `- add:` with options names `add`), unquoted.
pub(super) fn yaml_values(source: &str, keys: &[&str]) -> Vec<String> {
    let unquote = |text: &str| text.trim().trim_matches(['"', '\'']).to_string();
    let mut found = Vec::new();
    // The indentation of the key whose block list is being read.
    let mut list: Option<usize> = None;
    for line in source.lines() {
        let line = line.split(" #").next().unwrap_or_default().trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if let Some(depth) = list {
            match trimmed.strip_prefix("- ") {
                Some(item) if indent >= depth => {
                    let name = item.split_once(": ").map_or(item, |(name, _)| name);
                    found.push(unquote(name.trim_end_matches(':')));
                    continue;
                }
                // The options of an item.
                _ if indent > depth => continue,
                _ => list = None,
            }
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        if !keys.contains(&key) {
            continue;
        }
        let value = value.trim();
        match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            _ if value.is_empty() => list = Some(indent),
            Some(items) => found.extend(
                items
                    .split(',')
                    .map(unquote)
                    .filter(|item| !item.is_empty()),
            ),
            None => found.push(unquote(value)),
        }
    }
    found
}

/// Every string in a value, at any depth (the entries of webpack's `{ app: "./src/app" }`).
pub(super) fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        Value::Object(object) => object.values().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

/// The glob of a test path a configuration gives: a folder is everything in it.
fn test_path(root: &Path, path: &str) -> String {
    let path = path.trim_start_matches("./").trim_end_matches('/');
    match root.join(path).is_dir() {
        true => format!("{path}/**"),
        false => path.to_string(),
    }
}

/// The globs of an entry path: itself, and with any extension when it has none (`./src/app`);
/// everything in it when it is a folder (`./src/runtime/`).
pub(super) fn entry(path: &str) -> Vec<String> {
    let path = path.trim_start_matches("./");
    if let Some(folder) = path.strip_suffix('/') {
        return vec![format!("{folder}/**")];
    }
    match Path::new(path).extension() {
        Some(_) => vec![path.to_string()],
        None => vec![path.to_string(), format!("{path}.*")],
    }
}

/// The package a name in a configuration stands for: the first of its expansions the project
/// declares, else the tool's own expansion. `None` for a file and for a name built into the
/// tool (`eslint:recommended`).
fn expand(name: &str, key: &Key, context: &Context) -> Option<String> {
    // Babel's `module:x` is the package `x`; ESLint's `plugin:react/recommended` names the
    // plugin before the last `/`.
    let (name, key) = match (name.strip_prefix("module:"), name.strip_prefix("plugin:")) {
        (Some(package), _) => (package, &FULL),
        (_, Some(rest)) => (
            rest.rsplit_once('/').map_or(rest, |(plugin, _)| plugin),
            &PLUGIN,
        ),
        _ => (name, key),
    };
    if name.starts_with(['.', '/']) || name.contains(':') {
        return None;
    }
    let candidates = candidates(name, key);
    candidates
        .iter()
        .find(|candidate| context.declared.contains(*candidate))
        .or(candidates.first())
        .cloned()
}

const PLUGIN: Key = key("plugins", "eslint-plugin", "eslint-plugin");
const FULL: Key = key("", "", "");

/// The packages a name can be, in the order they are tried.
fn candidates(name: &str, key: &Key) -> Vec<String> {
    let package = sugomi_core::resolve::package_name(name).to_string();
    if key.prefix.is_empty() {
        return vec![package];
    }
    match name.strip_prefix('@') {
        Some(scoped) => {
            let (scope, rest) = scoped.split_once('/').unwrap_or((scoped, ""));
            let rest = rest.split('/').next().unwrap_or_default();
            if rest.is_empty() {
                return vec![format!("@{scope}/{}", key.prefix)];
            }
            vec![
                format!("@{scope}/{}-{rest}", key.prefix),
                format!("@{scope}/{}-{rest}", key.scoped_prefix),
                package,
            ]
        }
        None => {
            let first = name.split('/').next().unwrap_or(name);
            vec![format!("{}-{first}", key.prefix), package]
        }
    }
}

/// A configuration file: JavaScript (also recorded as a file the tool loads), JSON with
/// comments, or else YAML. `None` when there is no such file.
fn load(root: &Path, name: &str, contribution: &mut Contribution) -> Option<Value> {
    let javascript = [".js", ".cjs", ".mjs", ".jsx", ".ts", ".cts", ".mts", ".tsx"];
    if javascript.iter().any(|extension| name.ends_with(extension)) {
        return contribution.read(root, name);
    }
    let source = std::fs::read_to_string(root.join(name)).ok()?;
    if name.ends_with(".toml") {
        return Some(toml(&source));
    }
    let json = sugomi_core::workspaces::without_comments(&source);
    Some(serde_json::from_str(&json).unwrap_or_else(|_| super::mocha::yaml(&source)))
}

// Vite and Vue ecosystem and web frameworks

pub const VITE_PWA_ASSETS_GENERATOR: Tool = Tool {
    name: "@vite-pwa/assets-generator",
    configs: &[
        "pwa-assets.config.js",
        "pwa-assets.config.cjs",
        "pwa-assets.config.mjs",
        "pwa-assets.config.ts",
        "pwa-assets.config.cts",
        "pwa-assets.config.mts",
    ],
    ..BASE
};

#[cfg(test)]
mod tests {
    use super::super::Context;
    use super::super::testing::*;
    use super::{expand, key, line_values, yaml_values};
    use serde_json::json;

    #[test]
    fn oxlint_loads_its_js_plugins_from_files_and_packages() {
        let dir = project(&[(
            ".oxlintrc.json",
            r#"{
                // Its own rules.
                "jsPlugins": ["./.oxlint/mobx.mjs", "eslint-plugin-a", { "name": "b", "specifier": "eslint-plugin-b" }],
                "overrides": [{ "files": ["x/**"], "jsPlugins": ["../rules/c.js"] }]
            }"#,
        )]);
        let found = setup(dir.path(), &declared(&["oxlint"]), &json!({}));
        assert_eq!(
            found.files,
            strings(&["./.oxlint/mobx.mjs", "../rules/c.js"])
        );
        assert_eq!(
            found.packages,
            declared(&["oxlint", "eslint-plugin-a", "eslint-plugin-b"])
        );
    }

    #[test]
    fn a_toml_configuration_gives_its_top_level_keys() {
        let dir = project(&[(
            "wrangler.toml",
            "# the worker\nname = \"api\"\nmain = 'src/worker.ts' # entry\ncompat = 1\n\n\
             [env.staging]\nmain = \"src/other.ts\"\n",
        )]);
        let found = setup(dir.path(), &declared(&["wrangler"]), &json!({}));
        assert_eq!(found.production, strings(&["src/worker.ts"]));
        assert!(found.packages.contains("wrangler"));
    }

    #[test]
    fn conventional_entries_count_without_a_config_and_tauri_runs_its_commands() {
        let dir = project(&[(
            "src-tauri/tauri.conf.json",
            r#"{ "build": { "beforeDevCommand": "npm run dev", "before-build-command": { "script": "npm run build" } } }"#,
        )]);
        let found = setup(dir.path(), &declared(&["@temporalio/worker"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/workflows.{js,cjs,mjs,ts,cts,mts}",
                "src/workflows/index.{js,cjs,mjs,ts,cts,mts}",
            ])
        );
        assert_eq!(found.scripts, strings(&["npm run dev", "npm run build"]));
        assert_eq!(found.packages, declared(&["@tauri-apps/cli"]));
    }

    #[test]
    fn release_it_plugins_are_keys_its_hooks_commands_and_turbo_and_lerna_are_used() {
        let dir = project(&[
            (
                ".release-it.json",
                r#"{
                    "plugins": { "@release-it/conventional-changelog": { "preset": "angular" }, "release-it-pnpm": {} },
                    "hooks": { "before:init": ["npm test"], "after:bump": "auto-changelog -p" }
                }"#,
            ),
            ("turbo.json", "{}"),
            ("lerna.json", "{}"),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&[
                "@release-it/conventional-changelog",
                "lerna",
                "release-it",
                "release-it-pnpm",
                "turbo",
            ])
        );
        assert_eq!(found.scripts, strings(&["npm test", "auto-changelog -p"]));
    }

    #[test]
    fn test_keys_name_globs_files_and_folders_and_conventions_need_no_config() {
        let dir = project(&[
            (
                "web-test-runner.config.mjs",
                r#"export default { files: ["./wtr/", "!skip/**"], groups: [{ files: "g/**/*.test.js" }] };"#,
            ),
            ("wtr/a.test.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["@web/test-runner"]), &json!({}));
        assert_eq!(found.tests, strings(&["wtr/**", "g/**/*.test.js"]));
        assert_eq!(found.packages, declared(&["@web/test-runner"]));
        let empty = project(&[]);
        let found = setup(empty.path(), &declared(&["evalite"]), &json!({}));
        assert_eq!(found.tests, strings(&["**/*.eval.ts", "**/*.eval.mts"]));
        assert!(found.packages.is_empty());
    }

    #[test]
    fn yaml_values_take_scalars_flow_lists_and_block_lists_at_any_depth() {
        let source = "# top\nplugins: [a, 'b', ]\nother:\n  plugins:\n    - c # comment\n\n    \
                      - d:\n        x: 1\n    - e: { y: 2 }\n  next: 1\nlast:\n  handler: \"f\"\n\
                      plugins:\n- g\nnot yaml\n";
        assert_eq!(
            yaml_values(source, &["plugins", "handler"]),
            ["a", "b", "c", "d", "e", "f", "g"]
        );
    }

    #[test]
    fn line_keys_take_each_command_at_any_depth_unquoted() {
        let source = "pre-commit:\n  commands:\n    lint:\n      run: eslint .\n    \
                      types:\n      run: \"tsc --noEmit\"\n      runner:\npre-push:\n  run:\n";
        assert_eq!(line_values(source, &["run"]), ["eslint .", "tsc --noEmit"]);
    }

    #[test]
    fn hooks_commands_entries_tests_and_named_objects_are_read() {
        let dir = project(&[
            (
                ".lintstagedrc",
                "{ \"*.js\": [\"eslint --fix\", \"prettier -w\"] }",
            ),
            (
                "webpack.config.js",
                r#"module.exports = { entry: { app: "./src/app", vendor: ["./src/v.js"], other: process.env.ENTRY }, module: { rules: [{ use: ["css-loader", { loader: "x-loader" }] }] } };"#,
            ),
        ]);
        std::fs::create_dir_all(dir.path().join(".husky")).unwrap();
        std::fs::create_dir_all(dir.path().join(".storybook")).unwrap();
        std::fs::write(
            dir.path().join(".husky/pre-push"),
            "#!/bin/sh\n. \"$(dirname -- \"$0\")/_/husky.sh\"\n\nnpm test\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join(".storybook/main.ts"),
            r#"export default { framework: { name: "@storybook/vue3-vite" }, addons: [{ name: "a" }, "b", ["c", {}], {}], stories: [] };"#,
        )
        .unwrap();
        let manifest = json!({ "prisma": { "seed": "node seed.js", "schema": 1 } });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert_eq!(
            found.scripts,
            strings(&["npm test", "eslint --fix", "prettier -w", "node seed.js"])
        );
        assert_eq!(
            found.production,
            strings(&["src/app", "src/app.*", "src/v.js"])
        );
        assert_eq!(found.tests, strings(&["**/*.stories.*"]));
        for package in [
            "@storybook/vue3-vite",
            "a",
            "b",
            "c",
            "css-loader",
            "x-loader",
            "husky",
        ] {
            assert!(found.packages.contains(package), "{package}");
        }
    }

    #[test]
    fn a_key_without_a_prefix_names_whole_packages() {
        let dir = project(&[]);
        let context = Context {
            root: dir.path(),
            declared: &declared(&[]),
            manifest: &json!({}),
            files: &[],
        };
        let parser = key("parser", "", "");
        assert_eq!(expand("@a/b/c", &parser, &context).as_deref(), Some("@a/b"));
        assert_eq!(expand("eslint:all", &parser, &context), None);
    }

    #[test]
    fn shorthands_expand_to_what_the_project_declares() {
        let dir = project(&[(
            ".eslintrc.json",
            r#"{
                "extends": ["airbnb/hooks", "@scope", "@vue/typescript/recommended", "./local.js", "module:x"],
                "plugins": ["@foo/bar", "react"],
                "overrides": [{ "parser": "vue-eslint-parser" }]
            }"#,
        )]);
        let found = setup(
            dir.path(),
            &declared(&["eslint", "@vue/eslint-config-typescript"]),
            &json!({}),
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@foo/eslint-plugin-bar",
                "@scope/eslint-config",
                "@vue/eslint-config-typescript",
                "eslint",
                "eslint-config-airbnb",
                "eslint-plugin-react",
                "vue-eslint-parser",
                "x",
            ])
        );
    }

    #[test]
    fn a_string_configuration_is_a_shared_one_and_a_tool_without_one_adds_nothing() {
        let dir = project(&[(".prettierrc", "\"@company/prettier-config\"")]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&["@company/prettier-config", "prettier"])
        );
        let manifest = json!({ "babel": [{ "presets": ["@babel/env"] }] });
        let found = setup(dir.path(), &declared(&["@babel/preset-env"]), &manifest);
        assert!(found.packages.contains("@babel/preset-env"));
        let dir = project(&[(
            ".eslintrc.yml",
            "extends:\n  - plugin:react/recommended\n  - module:@x/y\n",
        )]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&["@x/y", "eslint", "eslint-plugin-react"])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["eslint"]), &json!({}));
        assert!(found.packages.is_empty());
    }

    #[test]
    fn parcel_names_plugins_in_lists_and_by_file_pattern() {
        let dir = project(&[(
            ".parcelrc",
            r#"{
                "extends": ["@parcel/config-default"],
                "bundler": "@parcel/bundler-default",
                "transformers": { "*.svg": ["...", "@parcel/transformer-svg-react"], "*.md": "./md.js" },
                "packagers": { "*.html": "@parcel/packager-html" }
            }"#,
        )]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&[
                "@parcel/bundler-default",
                "@parcel/config-default",
                "@parcel/packager-html",
                "@parcel/transformer-svg-react",
                "parcel",
            ])
        );
    }

    #[test]
    fn tsdown_arguments_are_entries_and_panda_uses_postcss() {
        let dir = project(&[
            ("src/index.ts", ""),
            (".config/changelogithubrc.ts", "export default {};"),
            (
                "panda.config.mjs",
                r#"export default { presets: ["@pandacss/preset-panda"] };"#,
            ),
        ]);
        let manifest = json!({ "scripts": { "build": "tsdown --format esm src/index.ts" } });
        let found = setup(dir.path(), &declared(&["tsdown"]), &manifest);
        assert_eq!(found.production, strings(&["src/index.ts"]));
        assert_eq!(
            found.files,
            strings(&["./panda.config.mjs", "./.config/changelogithubrc.ts"])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@pandacss/dev",
                "@pandacss/preset-panda",
                "changelogithub",
                "postcss"
            ])
        );
    }

    #[test]
    fn a_folder_entry_is_everything_in_it() {
        assert_eq!(super::entry("./src/runtime/"), ["src/runtime/**"]);
    }

    #[test]
    fn expressive_code_and_the_files_lunaria_tracks_are_used() {
        let dir = project(&[
            ("ec.config.mjs", "export default {};"),
            (
                "lunaria.config.json",
                r#"{ "files": [{ "location": "src/content/**/*.md" }], "renderer": "./lunaria/renderer",
                     "dashboard": { "customCss": ["./a.css"], "favicon": { "inline": "./icon.svg" } } }"#,
            ),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/content/**/*.md",
                "lunaria/renderer",
                "lunaria/renderer.*",
                "a.css",
                "icon.svg",
            ])
        );
        assert_eq!(found.files, strings(&["./ec.config.mjs"]));
        assert_eq!(
            found.packages,
            declared(&["@lunariajs/core", "astro-expressive-code"])
        );
    }
}
