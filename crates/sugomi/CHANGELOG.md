# Changelog

## [0.14.3](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.14.2...sugomi-v0.14.3) (2026-12-30)


### Bug Fixes

* **dead:** a file a script runs by its path is an entry ([#190](https://github.com/sugomi-dev/sugomi-js/issues/190)) ([a2b4baf](https://github.com/sugomi-dev/sugomi-js/commit/a2b4baffb5498163fe1d30dc503b0a1ee5df713d))
* **dead:** a file that declares types for a module is used ([#191](https://github.com/sugomi-dev/sugomi-js/issues/191)) ([23121cc](https://github.com/sugomi-dev/sugomi-js/commit/23121cc8858a887e908b2fd6acc24a8cd3431362))
* **dead:** init translates Knip patterns and proposes examples and benchmarks ([#192](https://github.com/sugomi-dev/sugomi-js/issues/192)) ([78e4426](https://github.com/sugomi-dev/sugomi-js/commit/78e4426075572a4e4ab1198b7c9db25db3fd5a0a))
* **dead:** the files a Vite build takes as input are entries ([#187](https://github.com/sugomi-dev/sugomi-js/issues/187)) ([800b870](https://github.com/sugomi-dev/sugomi-js/commit/800b870896d537538a715c5db65421bba931b5e9))
* **dead:** the files a wildcard in exports reaches are public ([#188](https://github.com/sugomi-dev/sugomi-js/issues/188)) ([93840d5](https://github.com/sugomi-dev/sugomi-js/commit/93840d5b819eea263b312c0fab70de6a00b6aa40))
* **dead:** the jsPlugins of an oxlint config are used ([#189](https://github.com/sugomi-dev/sugomi-js/issues/189)) ([a873bae](https://github.com/sugomi-dev/sugomi-js/commit/a873bae9bd86ee0f43925fd7b1c2db25d3c5851b))

## [0.14.2](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.14.1...sugomi-v0.14.2) (2026-12-30)


### Bug Fixes

* **dead:** a static method called through this is used ([#186](https://github.com/sugomi-dev/sugomi-js/issues/186)) ([baeaa84](https://github.com/sugomi-dev/sugomi-js/commit/baeaa84689ae70bd2206317694d256ef67a09733))


### Documentation

* the contributing guide in English ([#184](https://github.com/sugomi-dev/sugomi-js/issues/184)) ([646a026](https://github.com/sugomi-dev/sugomi-js/commit/646a0268d0ddd123cd38a675af07136431fb6472))

## [0.14.1](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.14.0...sugomi-v0.14.1) (2026-12-23)


### Performance

* sugomi check on a 19,000-file monorepo takes about a second instead of minutes ([#182](https://github.com/sugomi-dev/sugomi-js/issues/182)) ([2ba7353](https://github.com/sugomi-dev/sugomi-js/commit/2ba735353c990ea7738fcb6d4641b21dbe0f0af5))

## [0.14.0](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.13.2...sugomi-v0.14.0) (2026-12-23)


### Features

* **baseline:** --ratchet fails when the baseline accepts a finding it did not at a git ref ([#173](https://github.com/sugomi-dev/sugomi-js/issues/173)) ([89b38bb](https://github.com/sugomi-dev/sugomi-js/commit/89b38bb789475cf5e7e80569e4814ae8db4c2aa6))
* **check:** --watch checks again at each change, telling what it finds anew and no longer finds ([#174](https://github.com/sugomi-dev/sugomi-js/issues/174)) ([1698b41](https://github.com/sugomi-dev/sugomi-js/commit/1698b4116a9437c65d908b7e991688284876073e))
* **diff:** an action that posts what a pull request changed in the module graph as one comment ([#178](https://github.com/sugomi-dev/sugomi-js/issues/178)) ([bf0f8a2](https://github.com/sugomi-dev/sugomi-js/commit/bf0f8a2ec4c12fb0f4b6e6f2adbeda0e6c1c63e6))
* **hooks:** sugomi hooks install --gemini, --codex and --cursor, with the hook each harness runs ([#168](https://github.com/sugomi-dev/sugomi-js/issues/168)) ([02dc10c](https://github.com/sugomi-dev/sugomi-js/commit/02dc10c7f81dff69c4be34f6851a3a34c0ee0889))
* **hook:** the pre-write hook refuses a write that pushes a module over its budget ([#180](https://github.com/sugomi-dev/sugomi-js/issues/180)) ([4a36124](https://github.com/sugomi-dev/sugomi-js/commit/4a36124249aa48941da5a78dbcc1a7e0eb2f8cea))
* **layers:** a folder of from written &lt;name&gt; captures it for to, exceptTo and only ([#158](https://github.com/sugomi-dev/sugomi-js/issues/158)) ([e190ab4](https://github.com/sugomi-dev/sugomi-js/commit/e190ab4386822775efcf9f12c18099532fa03dfd))
* **layers:** a forbid rule may count only dynamic or static imports, or those that resolve to nothing ([#164](https://github.com/sugomi-dev/sugomi-js/issues/164)) ([27fe948](https://github.com/sugomi-dev/sugomi-js/commit/27fe9488672d666b03398a6128befb085708b2e6))
* **layers:** cycles take viaOnly and viaNot, the files a reported loop may and may not pass through ([#163](https://github.com/sugomi-dev/sugomi-js/issues/163)) ([9e16fb4](https://github.com/sugomi-dev/sugomi-js/commit/9e16fb4642fd53c2eee21f6795f7f1578030b137))
* **layers:** owners keeps a file from importing one that another team owns in CODEOWNERS ([#172](https://github.com/sugomi-dev/sugomi-js/issues/172)) ([858213a](https://github.com/sugomi-dev/sugomi-js/commit/858213ad8449e6c8f9bba90a0553d83795583d2b))
* **layers:** publicApi lets files outside a module import only its entry files ([#166](https://github.com/sugomi-dev/sugomi-js/issues/166)) ([ba80b55](https://github.com/sugomi-dev/sugomi-js/commit/ba80b557e1a8b8ed083b2fb1c57500ac1e55fbb7))
* **layers:** tags and tagRules say what the files of a tag may import, by the tags of the imported file ([#169](https://github.com/sugomi-dev/sugomi-js/issues/169)) ([2d7dac6](https://github.com/sugomi-dev/sugomi-js/commit/2d7dac6469c6af47fa21310aa6e2f2fbb4277402))
* **licenses:** sugomi licenses finds the dependencies whose license the project forbids or does not allow ([#161](https://github.com/sugomi-dev/sugomi-js/issues/161)) ([8632fde](https://github.com/sugomi-dev/sugomi-js/commit/8632fdecc70ac9e36f8ce840ef27add8bc5cd843))
* **map:** draw a focus, what reaches a file, and graphviz dot ([#160](https://github.com/sugomi-dev/sugomi-js/issues/160)) ([ae7e407](https://github.com/sugomi-dev/sugomi-js/commit/ae7e407d614739fdaa9fbd5196e515d342e6b8d7))
* **map:** html is one page to explore the graph, its cycles and what the layers find ([#171](https://github.com/sugomi-dev/sugomi-js/issues/171)) ([45333fc](https://github.com/sugomi-dev/sugomi-js/commit/45333fc9fb53db46b7653f26e61b85583204181c))
* **map:** the html page draws the graph with mermaid, with numbers, a details panel, zoom and themes ([#177](https://github.com/sugomi-dev/sugomi-js/issues/177)) ([fc7161a](https://github.com/sugomi-dev/sugomi-js/commit/fc7161af131ab959bd95b0f401f8342fe16a8253))
* **metrics:** budgets cap the coupling of a module, and a module over its budget is a finding ([#167](https://github.com/sugomi-dev/sugomi-js/issues/167)) ([b1d1371](https://github.com/sugomi-dev/sugomi-js/commit/b1d137161b74a65148540e59146b162ef2d07396))
* sugomi diff says what a branch changed in the module graph since a git ref ([#175](https://github.com/sugomi-dev/sugomi-js/issues/175)) ([0daa0d6](https://github.com/sugomi-dev/sugomi-js/commit/0daa0d6c2aea8859da7f305310a51c042d66ec29))
* sugomi hotspots ranks the files by their commits times their complexity ([#170](https://github.com/sugomi-dev/sugomi-js/issues/170)) ([9e98eb2](https://github.com/sugomi-dev/sugomi-js/commit/9e98eb2c00d42e02f98a8f271c4582a7068f8744))
* sugomi metrics reports the coupling and instability of each module ([#159](https://github.com/sugomi-dev/sugomi-js/issues/159)) ([fb44015](https://github.com/sugomi-dev/sugomi-js/commit/fb440152134327737a2374f1dca54bc15be25a47))
* the map tool of mcp takes focus, reaches and format, and licenses reads every workspace ([#165](https://github.com/sugomi-dev/sugomi-js/issues/165)) ([f1d5284](https://github.com/sugomi-dev/sugomi-js/commit/f1d5284e10b6330774799aa4cab9ac24b2d18aa4))


### Bug Fixes

* **hooks:** a hotspot touched by one commit says 1 commit ([#176](https://github.com/sugomi-dev/sugomi-js/issues/176)) ([876ca1f](https://github.com/sugomi-dev/sugomi-js/commit/876ca1f0d870a7908b479b03efdb3f43508b7236))
* **map:** mark only the import a finding blames when two imports share a line ([#179](https://github.com/sugomi-dev/sugomi-js/issues/179)) ([0fa4afa](https://github.com/sugomi-dev/sugomi-js/commit/0fa4afa181b7bccebfa79dd2da79ab5b68f23c8f))

## [0.13.2](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.13.1...sugomi-v0.13.2) (2026-12-22)


### Bug Fixes

* **baseline:** sugomi writes what each finding was apart from the note, which says why it is accepted ([#154](https://github.com/sugomi-dev/sugomi-js/issues/154)) ([05bcb0b](https://github.com/sugomi-dev/sugomi-js/commit/05bcb0bb91c9c895d8e5c9b52a4864e293d67c72))
* **conventions:** pair and mirror rules take ignoreFiles, the files that need no companion ([#155](https://github.com/sugomi-dev/sugomi-js/issues/155)) ([c1c2932](https://github.com/sugomi-dev/sugomi-js/commit/c1c293267da7887edd6538cc3ae2eb0ea83c5ee3))
* **env:** the variables of the operating system need no documenting, and sugomi.json can ignore others ([#153](https://github.com/sugomi-dev/sugomi-js/issues/153)) ([3746338](https://github.com/sugomi-dev/sugomi-js/commit/3746338585c096133de60fc96625ecde6b659418))
* **hooks:** a hook run from a folder of the project finds its root and its binary ([#152](https://github.com/sugomi-dev/sugomi-js/issues/152)) ([9bcef7c](https://github.com/sugomi-dev/sugomi-js/commit/9bcef7ca5f61b270a97e89ff45db4909492826e5))
* **hooks:** a path through a symbolic link to the project is inside it ([#157](https://github.com/sugomi-dev/sugomi-js/issues/157)) ([68b15d8](https://github.com/sugomi-dev/sugomi-js/commit/68b15d894464490b120cd10e02e182ce5b45c420))

## [0.13.1](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.13.0...sugomi-v0.13.1) (2026-12-21)


### Bug Fixes

* doctor --verify plants no violation in a file that layers ignores ([#149](https://github.com/sugomi-dev/sugomi-js/issues/149)) ([21e1ee1](https://github.com/sugomi-dev/sugomi-js/commit/21e1ee1e67141ff6fa24495d265107759e10059e))


### Documentation

* the root readme presents the sugomi suite, and the dead code readme moves to crates/prunr ([#150](https://github.com/sugomi-dev/sugomi-js/issues/150)) ([c49b682](https://github.com/sugomi-dev/sugomi-js/commit/c49b682813d8d7c9d5f92e953a1938e317536ced))

## [0.13.0](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.12.0...sugomi-v0.13.0) (2026-12-21)


### ⚠ BREAKING CHANGES

* **layers:** decisions, rule levels and the import rules of archwarden ([#143](https://github.com/sugomi-dev/sugomi-js/issues/143))
* sugomi dead schema is now sugomi schema.

### Features

* **core:** the graph has the imports in JSDoc types and the line of each import ([#138](https://github.com/sugomi-dev/sugomi-js/issues/138)) ([c0d87c4](https://github.com/sugomi-dev/sugomi-js/commit/c0d87c443132ce3bdace6e1046538b4eccdd4482))
* **layers:** decisions, rule levels and the import rules of archwarden ([#143](https://github.com/sugomi-dev/sugomi-js/issues/143)) ([f1e426d](https://github.com/sugomi-dev/sugomi-js/commit/f1e426d8e31e70506aff3f2746812832d3c7bf21))
* **layers:** sugomi layers finds the imports that go against the layers of sugomi.json ([#139](https://github.com/sugomi-dev/sugomi-js/issues/139)) ([485376f](https://github.com/sugomi-dev/sugomi-js/commit/485376fd10562510dd8f9712c7904002a9fc0144))
* sugomi check, claude code hooks, describe, scaffold and agent-guide ([#146](https://github.com/sugomi-dev/sugomi-js/issues/146)) ([a4940a7](https://github.com/sugomi-dev/sugomi-js/commit/a4940a769ba4995f516fa5ebe615084af95b02c2))
* **sugomi:** the layers tool of sugomi mcp says what a file may import and why not ([#142](https://github.com/sugomi-dev/sugomi-js/issues/142)) ([72404da](https://github.com/sugomi-dev/sugomi-js/commit/72404da9c95560165d31080ad28382f2d93c1962))
* the core reads each section of sugomi.json, and sugomi schema prints its schema ([#137](https://github.com/sugomi-dev/sugomi-js/issues/137)) ([cab58b4](https://github.com/sugomi-dev/sugomi-js/commit/cab58b46b91c920d77559c66cbc92e2eb71a57a7))

## [0.12.0](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.11.0...sugomi-v0.12.0) (2026-12-21)


### ⚠ BREAKING CHANGES

* the ignore comments are sugomi-ignore-*, and the map markers sugomi:map:*
* **prunr:** the config is sugomi.json, with the dead code config under dead

### Features

* **prunr:** the config is sugomi.json, with the dead code config under dead ([980bb54](https://github.com/sugomi-dev/sugomi-js/commit/980bb54919b4f53609b536714256e2cf75e7f3a1))
* **sugomi:** sugomi mcp serves the tools to an agent and teaches when to use them ([#133](https://github.com/sugomi-dev/sugomi-js/issues/133)) ([dfb810f](https://github.com/sugomi-dev/sugomi-js/commit/dfb810fa5a0d23471f5a43cd4fb9b4fe3dc0ee4c))
* the ignore comments are sugomi-ignore-*, and the map markers sugomi:map:* ([980bb54](https://github.com/sugomi-dev/sugomi-js/commit/980bb54919b4f53609b536714256e2cf75e7f3a1))

## [0.11.0](https://github.com/sugomi-dev/sugomi-js/compare/sugomi-v0.10.1...sugomi-v0.11.0) (2026-12-21)


### Features

* a baseline that only shrinks ([#6](https://github.com/sugomi-dev/sugomi-js/issues/6)) ([889d58b](https://github.com/sugomi-dev/sugomi-js/commit/889d58bf973885bf1fed52d64252403b257435bc))
* a github action that runs prunr check ([#91](https://github.com/sugomi-dev/sugomi-js/issues/91)) ([e894060](https://github.com/sugomi-dev/sugomi-js/commit/e89406061b13466ea89fe932b050ef3b8492afdd))
* a package a used package needs as a peer is used ([#38](https://github.com/sugomi-dev/sugomi-js/issues/38)) ([94bb118](https://github.com/sugomi-dev/sugomi-js/commit/94bb1189897b9a2d0e082dfbb77b44565d429942))
* a package the scripts of package.json run is used ([#19](https://github.com/sugomi-dev/sugomi-js/issues/19)) ([1662365](https://github.com/sugomi-dev/sugomi-js/commit/16623650469764cf7d945312daa52fefe7484b5c))
* a path inside a package of the repository in a config is an edge ([#116](https://github.com/sugomi-dev/sugomi-js/issues/116)) ([8f68bd8](https://github.com/sugomi-dev/sugomi-js/commit/8f68bd8d62c1d23e64942c1492742fffb8426ba2))
* a require built from a relative prefix uses every file it can reach ([#18](https://github.com/sugomi-dev/sugomi-js/issues/18)) ([e12ca9f](https://github.com/sugomi-dev/sugomi-js/commit/e12ca9f83e238c864b2be17148ce57e305bacf14))
* astro conventions and react router plugin ([#80](https://github.com/sugomi-dev/sugomi-js/issues/80)) ([b1f35ad](https://github.com/sugomi-dev/sugomi-js/commit/b1f35adff63ea17a8147520d430a67223acf0110))
* compile vue, svelte, astro and mdx files to their scripts ([#75](https://github.com/sugomi-dev/sugomi-js/issues/75)) ([cf87ad4](https://github.com/sugomi-dev/sugomi-js/commit/cf87ad41446be88b537bfda1d65cc1d1a6f222df))
* config schema, ignored dependencies and prunr init ([#5](https://github.com/sugomi-dev/sugomi-js/issues/5)) ([afecaaa](https://github.com/sugomi-dev/sugomi-js/commit/afecaaa578459cc48703fe0f571e88e1dd8315ed))
* **config:** load and validate prunr.json ([a9649f3](https://github.com/sugomi-dev/sugomi-js/commit/a9649f32e117bf436bb38130b984d8ea265e2648))
* corpus triage, fix --test-only, check --workspace, editor quick fixes and more plugins ([#103](https://github.com/sugomi-dev/sugomi-js/issues/103)) ([a13b9fc](https://github.com/sugomi-dev/sugomi-js/commit/a13b9fc494533d309b3d3aa77ab5224431e16487))
* declarative tool plugins for eslint, prettier, babel and commitlint ([#76](https://github.com/sugomi-dev/sugomi-js/issues/76)) ([0eb96ef](https://github.com/sugomi-dev/sugomi-js/commit/0eb96efc3ba179ccccd60ccd307fe01758222a35))
* **envdrift:** check that the code and .env.example agree on the environment ([#119](https://github.com/sugomi-dev/sugomi-js/issues/119)) ([d666039](https://github.com/sugomi-dev/sugomi-js/commit/d666039d09db64e6b9fc9d7a81563683d29f9df7))
* **facts:** read requires, their uses and exports from a CommonJS file ([8a532f7](https://github.com/sugomi-dev/sugomi-js/commit/8a532f7dfb2b7ac4479c024e67ace57149a6f682))
* github annotations and findings new since a commit ([#25](https://github.com/sugomi-dev/sugomi-js/issues/25)) ([7254ee4](https://github.com/sugomi-dev/sugomi-js/commit/7254ee41a272b22cd988141036be6878ba1ac243))
* ignore an export or a file with a comment, and report a comment that ignores nothing ([#24](https://github.com/sugomi-dev/sugomi-js/issues/24)) ([a84fbf8](https://github.com/sugomi-dev/sugomi-js/commit/a84fbf82eb75ca385458fa9625e9b4406f5c32a9))
* init translates a knip config ([#93](https://github.com/sugomi-dev/sugomi-js/issues/93)) ([ba9cff0](https://github.com/sugomi-dev/sugomi-js/commit/ba9cff027b04a4273e66833c9e5be06030c944a5))
* jest and vitest find their own tests, config and setup files ([#22](https://github.com/sugomi-dev/sugomi-js/issues/22)) ([5011821](https://github.com/sugomi-dev/sugomi-js/commit/5011821677fd6e5a209814cc911c7fae53d93921))
* jest's moduleNameMapper and __mocks__ and vite's resolve.alias resolve their names ([#70](https://github.com/sugomi-dev/sugomi-js/issues/70)) ([3a9aa78](https://github.com/sugomi-dev/sugomi-js/commit/3a9aa781d7075f23af68e2bc4ea50ce2098d2e2e))
* knip parity: plugins, unused types, catalogs, rules, ignore and a language server ([#101](https://github.com/sugomi-dev/sugomi-js/issues/101)) ([10b2bc2](https://github.com/sugomi-dev/sugomi-js/commit/10b2bc21036729e4ce245199e5ce5b434542bf8f))
* mocha, node --test, tap, ava, lab and borp test runners ([#56](https://github.com/sugomi-dev/sugomi-js/issues/56)) ([c89c586](https://github.com/sugomi-dev/sugomi-js/commit/c89c586bcb2725a23607a1340869c97acb51a6a9))
* **modmap:** draw the module graph of a project in mermaid, into its docs ([#125](https://github.com/sugomi-dev/sugomi-js/issues/125)) ([b9121af](https://github.com/sugomi-dev/sugomi-js/commit/b9121af70289c4ceac11c279680d06e745ac4866))
* monorepos are one graph with dependencies checked per package ([#33](https://github.com/sugomi-dev/sugomi-js/issues/33)) ([7be094f](https://github.com/sugomi-dev/sugomi-js/commit/7be094f53bb8c7b2e49145966b2083a3e572283e))
* namespace exports, plugin options, negated entries and check --watch ([#112](https://github.com/sugomi-dev/sugomi-js/issues/112)) ([00beeff](https://github.com/sugomi-dev/sugomi-js/commit/00beeff6684942e6190effd3a1041ab0c22d636d))
* next.js routes and the nestjs main are entries by convention ([#32](https://github.com/sugomi-dev/sugomi-js/issues/32)) ([9611941](https://github.com/sugomi-dev/sugomi-js/commit/96119417ff90923fe56d95e78a1925ce044b3c1d))
* packages a library loads by the names passed to it are used ([#95](https://github.com/sugomi-dev/sugomi-js/issues/95)) ([ab67260](https://github.com/sugomi-dev/sugomi-js/commit/ab6726011e329285678abd98ef5a945052bf48f5))
* playwright, drizzle kit and postcss plugins, and vitest projects ([#39](https://github.com/sugomi-dev/sugomi-js/issues/39)) ([e984ef6](https://github.com/sugomi-dev/sugomi-js/commit/e984ef67de77d2a5528438ef05874d4efc5c4d83))
* plugins for every tool knip has a plugin for ([#110](https://github.com/sugomi-dev/sugomi-js/issues/110)) ([56511d1](https://github.com/sugomi-dev/sugomi-js/commit/56511d14965c6ab0c5d35cf8684ec6358db823c4))
* ponto 1 do MVP — um grafo só ([ee7fb7c](https://github.com/sugomi-dev/sugomi-js/commit/ee7fb7c9b7a79daa9aa7e0658df02e2c3da47476))
* **project:** one module graph, each file parsed once ([49444fa](https://github.com/sugomi-dev/sugomi-js/commit/49444fabc881b3050c1aafbeaa6b512af4cf2e83))
* prunr check --production reports only what goes to production ([#53](https://github.com/sugomi-dev/sugomi-js/issues/53)) ([1b89ea2](https://github.com/sugomi-dev/sugomi-js/commit/1b89ea285670bacc22d03f670273b0b2a90cc06a))
* prunr check runs every check over one graph ([70ce3f0](https://github.com/sugomi-dev/sugomi-js/commit/70ce3f0a4769fcca0917f1e51d7873cb3c28ac20))
* prunr fix deletes the declaration an export leaves unused ([#31](https://github.com/sugomi-dev/sugomi-js/issues/31)) ([bb6170c](https://github.com/sugomi-dev/sugomi-js/commit/bb6170c87ba334efb255a77b93d6292eb6a24143))
* prunr fix removes what check reports, round after round ([#26](https://github.com/sugomi-dev/sugomi-js/issues/26)) ([affda30](https://github.com/sugomi-dev/sugomi-js/commit/affda301467e3ea3f9cdaf759e470df736da8bc8))
* prunr why explains why a file, an export or a package is alive ([#50](https://github.com/sugomi-dev/sugomi-js/issues/50)) ([893752a](https://github.com/sugomi-dev/sugomi-js/commit/893752a393bf3f2df69970e5a6a061ea69b2e6da))
* read esm and typescript in the same graph as commonjs ([#21](https://github.com/sugomi-dev/sugomi-js/issues/21)) ([a1a0590](https://github.com/sugomi-dev/sugomi-js/commit/a1a059089095c26b162dbfaa6177ab5d022c0844))
* report the esm exports of the same binding under two names ([#90](https://github.com/sugomi-dev/sugomi-js/issues/90)) ([6c6b016](https://github.com/sugomi-dev/sugomi-js/commit/6c6b0168c603743e530915b9e740437843e877d7))
* report the script binaries only an undeclared package provides ([#92](https://github.com/sugomi-dev/sugomi-js/issues/92)) ([998fec0](https://github.com/sugomi-dev/sugomi-js/commit/998fec057dca9a4558d3719b7ee6217e05923651))
* report the uncalled methods of exported classes in applications ([#89](https://github.com/sugomi-dev/sugomi-js/issues/89)) ([b04232e](https://github.com/sugomi-dev/sugomi-js/commit/b04232e80260f48f703b3bc157839eecfbba4a33))
* report the unused members of exported enums ([#88](https://github.com/sugomi-dev/sugomi-js/issues/88)) ([35a22dd](https://github.com/sugomi-dev/sugomi-js/commit/35a22dd3098441099311d394c62052cf5b15db84))
* report unused imports, leave other unused locals to biome ([#7](https://github.com/sugomi-dev/sugomi-js/issues/7)) ([13257dd](https://github.com/sugomi-dev/sugomi-js/commit/13257ddcb5bb1b191e92d4a0ba6e530762893190))
* **resolve:** resolve specifiers like Node.js and name packages ([410817e](https://github.com/sugomi-dev/sugomi-js/commit/410817e894b17064ac0685a63cb3b919c6b8a07b))
* sarif, code climate and markdown reports ([#52](https://github.com/sugomi-dev/sugomi-js/issues/52)) ([076b638](https://github.com/sugomi-dev/sugomi-js/commit/076b63800447012a9e4533a2c448267c3e91700a))
* **sugomi:** one binary for the tools, with affected as its first command ([#128](https://github.com/sugomi-dev/sugomi-js/issues/128)) ([b7970b2](https://github.com/sugomi-dev/sugomi-js/commit/b7970b2861844ded8a6c412108102b6f328df7e3))
* **sugomi:** prunr, modmap and envdrift become sugomi dead, map and env ([#129](https://github.com/sugomi-dev/sugomi-js/issues/129)) ([734a3ed](https://github.com/sugomi-dev/sugomi-js/commit/734a3ed00ca6b46a7b175718409d39fc657fc662))
* sveltekit and nuxt plugins ([#79](https://github.com/sugomi-dev/sugomi-js/issues/79)) ([b99b5e5](https://github.com/sugomi-dev/sugomi-js/commit/b99b5e5e65d7e2e08be6942ac03b0e52be60f408))
* tests keep nothing alive ([#4](https://github.com/sugomi-dev/sugomi-js/issues/4)) ([fd6a25d](https://github.com/sugomi-dev/sugomi-js/commit/fd6a25d8058a952622e742bc104b3f0a9e9005a8))
* testSupport, vitest --coverage, Next.js proxy and nested commands ([#114](https://github.com/sugomi-dev/sugomi-js/issues/114)) ([4bfe5ea](https://github.com/sugomi-dev/sugomi-js/commit/4bfe5ea63a3d69c329603efeb79d6a6694a964b4))
* the files the scripts run are entries ([#37](https://github.com/sugomi-dev/sugomi-js/issues/37)) ([3e5765a](https://github.com/sugomi-dev/sugomi-js/commit/3e5765a8e8b342b35d58fd50c4eda18c25035a57))
* the paths written in a config are the files the tool loads ([#94](https://github.com/sugomi-dev/sugomi-js/issues/94)) ([92da45a](https://github.com/sugomi-dev/sugomi-js/commit/92da45a3aa7a38960340794e5968d0fa44f1da0a))
* the stylesheets a file imports use packages ([#40](https://github.com/sugomi-dev/sugomi-js/issues/40)) ([1fc6eda](https://github.com/sugomi-dev/sugomi-js/commit/1fc6edaa4528b0443f544e77eaaa591512caa792))
* tool plugins for storybook, cypress, husky, lint-staged, tailwind, prisma, tsup, rollup and webpack ([#78](https://github.com/sugomi-dev/sugomi-js/issues/78)) ([e2298dc](https://github.com/sugomi-dev/sugomi-js/commit/e2298dc213e1b65109facfdee2f610942fc63112))
* turn plugins off or on in prunr.json ([#96](https://github.com/sugomi-dev/sugomi-js/issues/96)) ([db1d085](https://github.com/sugomi-dev/sugomi-js/commit/db1d0850816ce90e12f9ced12ee8cbb3dc4d31ab))
* typescript plugin reads tsconfig extends, types, plugins and references ([#73](https://github.com/sugomi-dev/sugomi-js/issues/73)) ([adc1748](https://github.com/sugomi-dev/sugomi-js/commit/adc17484a7442adbfb010cd058b52e4e9b18f03f))
* vite and react plugins, with absolute imports from the public dir ([#36](https://github.com/sugomi-dev/sugomi-js/issues/36)) ([0a65c48](https://github.com/sugomi-dev/sugomi-js/commit/0a65c48cbf1fed10b44e1b38e64860aa5e4bed58))
* vitepress plugin ([#81](https://github.com/sugomi-dev/sugomi-js/issues/81)) ([97057de](https://github.com/sugomi-dev/sugomi-js/commit/97057defa8956a85d063f1a2b25cf73bdc8a4a34))


### Bug Fixes

* a file that does not parse no longer stops the check ([#46](https://github.com/sugomi-dev/sugomi-js/issues/46)) ([768ec8d](https://github.com/sugomi-dev/sugomi-js/commit/768ec8d151e7c42ba99ccf2ebea90483d501a76b))
* a jsdoc import type uses its module ([#27](https://github.com/sugomi-dev/sugomi-js/issues/27)) ([6faa4fd](https://github.com/sugomi-dev/sugomi-js/commit/6faa4fd57e9156e9055c6fa80fdc70005f539162))
* a package any package.json above the file declares is not missing ([#49](https://github.com/sugomi-dev/sugomi-js/issues/49)) ([fb5d63c](https://github.com/sugomi-dev/sugomi-js/commit/fb5d63cb6d4832964814da3fd3bac94c36dfa2f8))
* a root dependency that the packages using it declare themselves is unused ([#86](https://github.com/sugomi-dev/sugomi-js/issues/86)) ([77ffe5b](https://github.com/sugomi-dev/sugomi-js/commit/77ffe5b16bab78f3a331381b6993eb0139ddc039))
* a tsconfig that cannot be loaded no longer leaves every import unresolved ([#48](https://github.com/sugomi-dev/sugomi-js/issues/48)) ([141fb7a](https://github.com/sugomi-dev/sugomi-js/commit/141fb7a3041639acd3495e3c52e930e3f1cd0cb2))
* an editor underlines the name of a finding, not the first word of its line ([#107](https://github.com/sugomi-dev/sugomi-js/issues/107)) ([f26c547](https://github.com/sugomi-dev/sugomi-js/commit/f26c5475010b3c6d7b4b7d7875901d434e60e5af))
* an import() in a jsdoc code example is prose, not an import ([#69](https://github.com/sugomi-dev/sugomi-js/issues/69)) ([16371c1](https://github.com/sugomi-dev/sugomi-js/commit/16371c10c1b54cfbe4b22f0beea664c18c653a1c))
* bin entries, the exported value passed to a function, and tracked files an ignore pattern matches ([#63](https://github.com/sugomi-dev/sugomi-js/issues/63)) ([0ca9eba](https://github.com/sugomi-dev/sugomi-js/commit/0ca9eba4e0f036a77d661518b71d15fdf469bbb0))
* compile single-file components per package and skip svelte prop exports ([#77](https://github.com/sugomi-dev/sugomi-js/issues/77)) ([dc859a5](https://github.com/sugomi-dev/sugomi-js/commit/dc859a5ca9a6c9f0e3cd78e56e5d2d6728d68ae5))
* every entry a published package declares is an entry, found in its source ([#60](https://github.com/sugomi-dev/sugomi-js/issues/60)) ([5c586d1](https://github.com/sugomi-dev/sugomi-js/commit/5c586d1ae3823a43e60916da57bd091d0ddd6fbb))
* false positives from a 55-project corpus ([#59](https://github.com/sugomi-dev/sugomi-js/issues/59)) ([451a314](https://github.com/sugomi-dev/sugomi-js/commit/451a314a3fa7475f985c89a4677b5814663c5218))
* find the entry exports declares, in the source a build compiles it from ([#51](https://github.com/sugomi-dev/sugomi-js/issues/51)) ([67be7c8](https://github.com/sugomi-dev/sugomi-js/commit/67be7c8953d0055b69491705fee7cb13812ffaf1))
* follow arguments a script forwards to another, and a tool run through its own bin ([#65](https://github.com/sugomi-dev/sugomi-js/issues/65)) ([76a3c56](https://github.com/sugomi-dev/sugomi-js/commit/76a3c563f98c5bddc02e86751ee8c2adbb9b1cca))
* **mocha:** skip the values of the watch, parallel and node flags ([#84](https://github.com/sugomi-dev/sugomi-js/issues/84)) ([fc99f25](https://github.com/sugomi-dev/sugomi-js/commit/fc99f25b6e497e2bad73c23d651bc6036912e2f7))
* **prunr:** a script that runs the build output starts at its source ([#126](https://github.com/sugomi-dev/sugomi-js/issues/126)) ([eef411d](https://github.com/sugomi-dev/sugomi-js/commit/eef411d7cfb436da5c6d394bd33fe3d795b8d576))
* publish the main npm package as @prunr/prunr ([#11](https://github.com/sugomi-dev/sugomi-js/issues/11)) ([c8814ba](https://github.com/sugomi-dev/sugomi-js/commit/c8814ba9ed6ca62d61ddbc860caa0685e7059821))
* read NODE_OPTIONS preloads, and let a package import itself by its name ([#54](https://github.com/sugomi-dev/sugomi-js/issues/54)) ([95e5a34](https://github.com/sugomi-dev/sugomi-js/commit/95e5a34d97c871a5699a8c8a94c22407c4cb8c3e))
* read package.json with a bom and fields of unexpected types ([#47](https://github.com/sugomi-dev/sugomi-js/issues/47)) ([ea068d1](https://github.com/sugomi-dev/sugomi-js/commit/ea068d1ff61e7d0bda38f2dd9c7d4c557fd9fc4c))
* read vitest projects written inline, and their test.dir ([#57](https://github.com/sugomi-dev/sugomi-js/issues/57)) ([486db1f](https://github.com/sugomi-dev/sugomi-js/commit/486db1f7f9748c2a0f199b12741fecdc8e879245))
* rename the action so the marketplace accepts it ([#99](https://github.com/sugomi-dev/sugomi-js/issues/99)) ([926be9b](https://github.com/sugomi-dev/sugomi-js/commit/926be9b5a528735c2de861a63b1a21ee56527864))
* the exports of a typescript namespace are its members, not the module's ([#68](https://github.com/sugomi-dev/sugomi-js/issues/68)) ([2ad5d00](https://github.com/sugomi-dev/sugomi-js/commit/2ad5d00634c03a1b19c13c6ec704d21a2213cf72))
* the root package can import the packages of the repository undeclared ([#55](https://github.com/sugomi-dev/sugomi-js/issues/55)) ([0d93c78](https://github.com/sugomi-dev/sugomi-js/commit/0d93c78ea89ffb98b01909f1e311435e4051dc81))
* the unresolved and missing findings the corpus triage showed ([#67](https://github.com/sugomi-dev/sugomi-js/issues/67)) ([f12d741](https://github.com/sugomi-dev/sugomi-js/commit/f12d7414651b58c6b8b6d8d7a6d319a52394d1ed))
* the vs code extension shows its icon and explains how to use it on the marketplace ([#105](https://github.com/sugomi-dev/sugomi-js/issues/105)) ([ac26abe](https://github.com/sugomi-dev/sugomi-js/commit/ac26abed9ef46f40515c2536a1d4b3f673549ba4))
* **why:** follow reexports and explain entries, own-file uses and [@types](https://github.com/types) ([#85](https://github.com/sugomi-dev/sugomi-js/issues/85)) ([fbc8d14](https://github.com/sugomi-dev/sugomi-js/commit/fbc8d147def4dfe001c15fc14e35cfd2ad291a66))


### Performance

* analyze and link the files in parallel ([#41](https://github.com/sugomi-dev/sugomi-js/issues/41)) ([0e1a441](https://github.com/sugomi-dev/sugomi-js/commit/0e1a4418a82a43bb0dcbfb3c09f17a2d2542f0a9))


### Documentation

* add brand identity and logo ([#15](https://github.com/sugomi-dev/sugomi-js/issues/15)) ([db6e26e](https://github.com/sugomi-dev/sugomi-js/commit/db6e26ea08ca2264d39824127fb1ebf8e86824bf))
* add the roadmap after the mvp ([#16](https://github.com/sugomi-dev/sugomi-js/issues/16)) ([9bf1102](https://github.com/sugomi-dev/sugomi-js/commit/9bf11023b0478cafb9b94953c731a6e40d1452a5))
* add the roadmap items a large monorepo showed ([#42](https://github.com/sugomi-dev/sugomi-js/issues/42)) ([eb69285](https://github.com/sugomi-dev/sugomi-js/commit/eb69285a781046fbdf0f5f20d202f857dcdd794c))
* close phase 3 in the roadmap and refresh the benchmark ([#97](https://github.com/sugomi-dev/sugomi-js/issues/97)) ([44c8b09](https://github.com/sugomi-dev/sugomi-js/commit/44c8b0993221a79f528abc0eb036e761fcb41df0))
* commits and pull requests are written in English ([133be31](https://github.com/sugomi-dev/sugomi-js/commit/133be318f27d7428e6702b293075016192e34b36))
* create a new npm package by hand, without a script ([#13](https://github.com/sugomi-dev/sugomi-js/issues/13)) ([4827b1a](https://github.com/sugomi-dev/sugomi-js/commit/4827b1abb0ea4faaa201f3d779fda4a09dbd19b7))
* english readme, and the case for prunr against knip ([#44](https://github.com/sugomi-dev/sugomi-js/issues/44)) ([121fd63](https://github.com/sugomi-dev/sugomi-js/commit/121fd6332d377b72f0b91310de3d7b78f301d63c))
* initial README, and point 1 of the MVP done ([9d6bd1e](https://github.com/sugomi-dev/sugomi-js/commit/9d6bd1e96e8388d7cbee839fa410232eb0a6a275))
* mvp definition and tdd rules ([f6df851](https://github.com/sugomi-dev/sugomi-js/commit/f6df851b3f1626f99d85da9b1652110162ba0e75))
* plan phase 3 in the roadmap ([#83](https://github.com/sugomi-dev/sugomi-js/issues/83)) ([507668f](https://github.com/sugomi-dev/sugomi-js/commit/507668f67bf3aadf1a65684bee709787065e15e1))
* record phase 1 and the benchmark against knip ([#58](https://github.com/sugomi-dev/sugomi-js/issues/58)) ([1fabc46](https://github.com/sugomi-dev/sugomi-js/commit/1fabc466d3f4bc34c34a91a653a826b792fb9511))
* record the corpus numbers on the final phase 1 main ([#66](https://github.com/sugomi-dev/sugomi-js/issues/66)) ([4b0fbe2](https://github.com/sugomi-dev/sugomi-js/commit/4b0fbe26f15cd5316707288f39d416b8b9994a4d))
* record what the does-not-exist findings of the 100-project corpus are ([#72](https://github.com/sugomi-dev/sugomi-js/issues/72)) ([02dc8ac](https://github.com/sugomi-dev/sugomi-js/commit/02dc8ac461af861917c14751726de2357fe24a7c))
* record why knip reports webpack's declaration types and prunr does not ([#64](https://github.com/sugomi-dev/sugomi-js/issues/64)) ([62730b3](https://github.com/sugomi-dev/sugomi-js/commit/62730b312f92f534ecaa88c113a0d6874e5a8027))
* rewrite the readme and move the reference into docs/guide ([#34](https://github.com/sugomi-dev/sugomi-js/issues/34)) ([d84b0ac](https://github.com/sugomi-dev/sugomi-js/commit/d84b0ac6026b86d554f009d943a8810b0a9b8d55))
* roadmap items for fix declarations, test-only, plugin toggles and name-loaded packages ([#29](https://github.com/sugomi-dev/sugomi-js/issues/29)) ([b36b719](https://github.com/sugomi-dev/sugomi-js/commit/b36b7190eb53c60ff9760a02a2fb30b061a98482))
* the benchmark and the triage of the 55-project corpus ([#62](https://github.com/sugomi-dev/sugomi-js/issues/62)) ([d2fb629](https://github.com/sugomi-dev/sugomi-js/commit/d2fb629809b81d50ac1b7c5ce4538547b0ba6e96))
* triage what only knip reports ([#87](https://github.com/sugomi-dev/sugomi-js/issues/87)) ([fee5b31](https://github.com/sugomi-dev/sugomi-js/commit/fee5b31c26e0e658f61159a115e0c129fcec9fed))
* update the knip agreement after phase 2 ([#82](https://github.com/sugomi-dev/sugomi-js/issues/82)) ([1830c81](https://github.com/sugomi-dev/sugomi-js/commit/1830c813e15cc56bc0d90673dba508398a789745))
