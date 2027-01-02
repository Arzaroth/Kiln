import assert from "node:assert/strict"
import {readFileSync} from "node:fs"
import test from "node:test"
import vm from "node:vm"
import {fileURLToPath} from "node:url"

const read = file => readFileSync(new URL("../" + file, import.meta.url), "utf8")
const models = {}
vm.runInNewContext(read("Models.js"), models, {filename: fileURLToPath(new URL("../Models.js", import.meta.url))})
const parse = (kind, data) => models.parse(kind, JSON.stringify(data))
const recipe = {kind: "text", id: "qwen-3.8", available: true, memory_gib: 22, ram_gib: 3, memory_kind: "vram"}
const local = {recipe: recipe.id, kind: "text", unit: "active", sub_state: "running"}
const remote = {...local, host: "studio", dns: "studio.example", id: "studio/" + recipe.id}
const listing = (m, free = 8, pin = "") => models.inventory([recipe], {
    models: m ? {[recipe.id]: m} : {}
}, null, {[recipe.id]: 16.4}, free, pin, false)[0]
const network = (m, canShare = true) => models.inventory([], {models: {[recipe.id]: local}},
    {can_share: canShare, models: {[m.id]: m}}, {}, null, "", true)
const command = (row, action) => Array.from(models.command(row, action))

test("only compatible coding recipes appear, installed models survive catalog changes", () => {
    const catalog = parse("list", [recipe, {...recipe, id: "music", kind: "music"},
        {...recipe, id: "small", best: true}, {...recipe, id: "large", available: false},
        {...recipe, id: "--help"}, {...recipe, id: "bad/path"}])
    const rows = models.inventory(catalog, {models: {
        retired: {...local, recipe: "retired"}, video: {...local, recipe: "video", kind: "video"}
    }}, null, {}, null, "", false)
    assert.deepEqual(Array.from(rows, r => r.id), ["retired", "small", recipe.id])
    assert.equal(rows[1].recommended, true)
    assert.equal(models.inventory(catalog, null, null, {}, null, "", false).length, 0)
})

test("memory admission distinguishes host RAM from discrete VRAM", () => {
    assert.equal(models.freeRam("MemAvailable: 3145728 kB\nGPUReclaim: 1048576 kB"), 4)
    assert.equal(models.freeRam("MemFree: 0 kB"), null)
    assert.deepEqual(command(listing(null, 2), "setup"), [])
    assert.deepEqual(command(listing(null, 3), "setup"), ["omarchy-models", "use", "--detach", recipe.id])
    const stopped = {...local, unit: "inactive"}
    assert.deepEqual(command(listing({...stopped, fits: false}), "start"), [])
    assert.deepEqual(command(listing(stopped), "start"), ["omarchy-models", "start", recipe.id])
    assert.equal(listing(local).memory, 16.4)
    assert.equal(listing(stopped).memory, 22)
})

test("actions target a single recipe in its current state", () => {
    const running = listing(local)
    assert.deepEqual(command(running, "stop"), ["omarchy-models", "stop", recipe.id])
    assert.deepEqual(command(running, "remove"), ["omarchy-models", "remove", recipe.id])
    assert.deepEqual(command(running, "launch"), ["omarchy-agent", "--local-model", recipe.id])
    assert.deepEqual(command(running, "default"), ["omarchy-default-agent", "--select", "local", recipe.id])
    assert.deepEqual(command(listing(local, 8, recipe.id), "default"), [])
    assert.deepEqual(command(running, "update"), [])
    assert.deepEqual(command(listing({...local, update: {}}), "update"), ["omarchy-models", "update", "--detach", recipe.id])
    for (const unit of ["activating", "deactivating", "removing"])
        assert.equal(listing({...local, unit}).actions.length, 0)
})

test("setup and update progress use reported bytes and handle failures", () => {
    const install = {phase: "downloading", done_bytes: 25, total_bytes: 100, rate_bytes_s: 125}
    const downloading = listing({...local, unit: "installing", install})
    assert.equal(downloading.progress.fraction, 0.25)
    assert.equal(downloading.progress.rate, 125)
    assert.deepEqual(Array.from(downloading.actions), ["remove"])
    const updating = listing({...local, updating: true, update_progress: {...install, done_bytes: 150}})
    assert.equal(updating.progress.fraction, 1)
    assert.equal(updating.actions.length, 0)
    const failed = listing({...local, unit: "installing", install: {phase: "failed"}, error: "No space"})
    assert.equal(failed.error, "No space")
    assert.equal(failed.state, "failed")
    assert.ok(command(failed, "setup").length > 0)
})

test("sharing never targets a peer and pairing uses DNS before Pi uses host/recipe", () => {
    const [own, peer] = network(remote)
    assert.deepEqual(command(own, "share"), ["omarchy-models", "share", recipe.id])
    assert.deepEqual(command(network(remote, false)[0], "share"), [])
    const shared = models.inventory([], {models: {[recipe.id]: {...local, shared: true, unit: "inactive"}}},
        null, {}, null, "", true)[0]
    assert.deepEqual(command(shared, "unshare"), ["omarchy-models", "share", "--off", recipe.id])
    assert.deepEqual(command(peer, "pair"), ["omarchy-models", "pair", remote.dns, recipe.id])
    assert.deepEqual(command(peer, "launch"), [])
    const paired = network({...remote, paired: true})[1]
    assert.deepEqual(command(paired, "launch"), ["omarchy-agent", "--local-model", remote.id])
    assert.deepEqual(command(paired, "default"), ["omarchy-default-agent", "--select", "local", remote.id])
    for (const action of ["remove", "stop", "share", "update", "pair"])
        assert.deepEqual(command(paired, action), [])
    assert.equal(network({...remote, offline: "unreachable"})[1].actions.length, 0)
})

test("reject malformed snapshots, host options and substituted identities", () => {
    assert.equal(models.parse("status", "{"), null)
    assert.equal(parse("status", {models: {other: local}}), null)
    assert.equal(parse("status", {models: {[recipe.id]: {...local, unit: "unknown"}}}), null)
    assert.equal(parse("network", {models: {[remote.id]: remote}}).models[remote.id].host, "studio")
    for (const dns of ["--help", "x; touch /tmp/x", "a\nb", "host/other", "x".repeat(64)])
        assert.equal(parse("network", {models: {[remote.id]: {...remote, dns}}}), null)
    assert.deepEqual(command({...listing(local), id: "other"}, "remove"), [])
    assert.deepEqual(command({...listing(local), recipe: "--all", id: "--all"}, "stop"), [])
    assert.deepEqual(command({...listing(local), actions: ["unknown"]}, "unknown"), [])
    assert.equal(listing({...local, name: "x".repeat(150)}).name.length, 120)
})

test("catalogs match and command output only reaches plain text", () => {
    const english = JSON.parse(read("i18n/en.json"))
    const french = JSON.parse(read("i18n/fr.json"))
    assert.deepEqual(Object.keys(french).sort(), Object.keys(english).sort())
    for (const [key, value] of Object.entries(english))
        assert.deepEqual(french[key].match(/%\d/g), value.match(/%\d/g), key)
    const markup = '<img src="https://invalid.example/">'
    assert.equal(listing({...local, name: markup}).name, markup)
    const qml = read("Manager.qml")
    assert.match(qml, /component Label: Text \{\s*textFormat: Text.PlainText/)
    assert.equal(qml.match(/\bText \{/g).length, 1)
    for (const line of (qml + read("Widget.qml")).split("\n").filter(l => l.includes("tooltipText:")))
        assert.match(line, /(?:labels|strings)\.t\("[a-z]+"\)/)
})

test("confirmation labels fit the fixed dialog buttons", () => {
    const keys = ["cancel", "upgrade"]
    for (const file of ["AddModel.qml", "AddService.qml", "ImageUpdates.qml"]) {
        const line = read(file).split("\n").find(text => text.includes("confirmText:"))
        const names = line.slice(line.indexOf("root.t(")).match(/"\w+"/g)
        assert.ok(names, file)
        keys.push(...names.map(name => name.slice(1, -1)))
    }
    const confirmed = read("Engine.qml").match(/if \((\[[^\]]+\])\.includes\(action\)\) \{\s*confirmation =/)
    keys.push(...JSON.parse(confirmed[1]))
    for (const language of ["en", "fr"]) {
        const catalog = JSON.parse(read(`i18n/${language}.json`))
        for (const key of keys) assert.ok(catalog[key].length <= 13, `${language} ${key}: ${catalog[key]}`)
    }
})

const unsupported = {
    id: "inkling-2-mini-gufo", kind: "text", name: "Inkling 2 Mini", runtime: "gufo",
    available: false, reason: "runtime gufo can't run on nvidia-rtx4080-super"
}
const oversized = {
    ...unsupported, id: "inkling-2-mini-llamacpp-cuda", runtime: "llamacpp-cuda-x86",
    reason: "needs 23.3 GiB GPU-addressable memory, this GPU has 16.0"
}

function offers(recipes, status = {models: {}}, sharing = false) {
    return Array.from(models.inventory(parse("list", recipes), status, null, {}, 32.4, "", sharing))
}

test("free host RAM never overrides the catalog's hardware restrictions", () => {
    const catalog = [unsupported, oversized]
    const commands = list => offers(list).flatMap(row => command(row, "setup"))
    assert.deepEqual(commands(catalog), [])
    assert.deepEqual(commands([...catalog, recipe]), ["omarchy-models", "use", "--detach", recipe.id])
})

test("no match shows read-only reasons with GPU limits before unsupported runtimes", () => {
    const rows = offers([unsupported, oversized, {...recipe, kind: "image"}])
    assert.deepEqual(rows.map(row => row.id), [oversized.id, unsupported.id])
    assert.equal(rows[0].state, "gpuLimit")
    assert.equal(rows[0].gpuNeeded, 23.3)
    assert.equal(rows[0].gpuTotal, 16)
    assert.equal(rows[1].state, "unsupported")
    assert.equal(rows[1].device, "nvidia-rtx4080-super")
    for (const row of rows) {
        assert.equal(row.actions.length, 0)
        assert.deepEqual(command(row, "remove"), [])
    }
    assert.equal(offers([unsupported, recipe]).length, 1)
    assert.equal(offers([unsupported], {models: {[recipe.id]: local}}).length, 1)
    assert.deepEqual(offers([unsupported], null), [])
    assert.deepEqual(offers([unsupported], {models: {}}, true), [])
    assert.deepEqual(offers([]), [])
})

test("unrecognized catalog reasons remain bounded plain text", () => {
    const [row] = offers([{...unsupported, reason: "a\n" + "b".repeat(500)}])
    assert.equal(row.state, "incompatible")
    assert.equal(row.reason.length, 300)
    assert.ok(row.reason.startsWith("a b"))
})

test("managed models and services are distinct from native commands and fallback aliases", () => {
    const ollama = {id: "ollama/demo:latest", runtime: "ollama", model: "demo:latest", kind: "ollama", loaded: false, actions: ["load", "remove"]}
    const strata = {id: "strata/q", runtime: "strata", model: "q", kind: "strata", loaded: false}
    const service = {id: "ab".repeat(6), running: true, health: "healthy"}
    const data = parse("stack", {
        models: [ollama, strata, ollama, null, {...strata, id: "strata/--help", model: "--help"}, {...strata, id: "omarchy/q", runtime: ["omarchy"]}, {...ollama, id: "other"}],
        services: {ollama: service, strata: {...service, running: false}, "open-webui": {...service, url: "http://example"}},
        routes: [{name: "translate", fallbacks: ["cloud"]}], errors: ["offline"]
    })
    assert.deepEqual(Array.from(data.models, m => m.id), [strata.id, ollama.id])
    const invalid = parse("stack", {models: [], services: {ollama: {...service, id: 123456789012}}})
    assert.equal(invalid.services.length, 0)
    assert.equal(data.fallback, "translate")
    assert.equal(data.errors, "offline")
    assert.equal(parse("stack", {models: {}, services: {}}), null)
    const cmd = (row, action) => Array.from(models.managedCommand(row, action, "/kiln", row.external ? "opencode" : "pi"))
    assert.deepEqual(cmd(data.models[0], "launch"), ["omarchy-launch-terminal", "--app-id=org.omarchy.agent", "-e", "/kiln", "opencode", strata.id])
    assert.deepEqual(cmd(data.models[0], "remove"), [])
    assert.deepEqual(cmd(data.models[1], "load"), ["/kiln", "load", ollama.id])
    assert.deepEqual(cmd(data.models[1], "remove"), ["/kiln", "remove", ollama.id, "--yes"])
    assert.deepEqual(cmd(data.services[1], "startService"), ["/kiln", "start", "strata", "--expected-id", service.id])
    assert.deepEqual(cmd(data.services[2], "webui"), ["/kiln", "webui"])
    assert.deepEqual(cmd(listing(local), "launch"), ["omarchy-agent", "--local-model", recipe.id])
})

test("Strata memory controls require the matching state and CLI action", () => {
    const model = {id: "strata/q", runtime: "strata", model: "q", kind: "strata", loaded: false}
    const row = extra => parse("stack", {models: [{...model, ...extra}], services: {}}).models[0]
    const actions = ["load", "unload", "remove"]
    for (const kind of ["basalt", "basalt-rtx40", "basalt-ada", "basalt-ampere", "strata", "openai"]) {
        const local = row({id: "local/q", runtime: "local", kind, actions})
        assert.deepEqual(Array.from(local.actions), kind === "openai" ? ["launch"] : ["launch", "load"])
    }
    const idle = row({actions})
    assert.deepEqual(Array.from(idle.actions), ["launch", "load"])
    assert.deepEqual(Array.from(row({actions, loaded: true}).actions), ["launch", "unload"])
    assert.deepEqual(Array.from(row({actions, loaded: null}).actions), ["launch"])
    assert.deepEqual(Array.from(row({actions: ["opencode", "pi"]}).actions), ["launch"])
    assert.deepEqual(Array.from(models.managedCommand(idle, "load", "/kiln")), ["/kiln", "load", model.id])
    assert.deepEqual(Array.from(models.managedCommand(idle, "remove", "/kiln")), [])
})

test("downloaded Strata models follow the configured one and only open a review", () => {
    const stack = context => parse("stack", {services: {}, models: [
        {id: "ollama/a", runtime: "ollama", model: "a", kind: "ollama", loaded: false},
        {id: "strata/q", runtime: "strata", model: "q", kind: "strata", loaded: false, context}]}).models
    const kept = {id: "strata/kept", model: "kept", family: "demo", variant: "Q4", size: 2, contexts: [262144, 8192, 32768]}
    const downloads = parse("downloads", [kept, {...kept, id: "strata/q", model: "q"}, null, {...kept, id: "strata/other"},
        {...kept, variant: "--x"}, {...kept, contexts: []}, {...kept, contexts: ["8k"]}])
    assert.deepEqual(Array.from(downloads, m => m.id), ["strata/kept", "strata/q"])
    assert.equal(parse("downloads", {}), null)
    const named = model => parse("downloads", [{...kept, id: "strata/" + model, model}]).length
    for (const model of ["demo:q4", "org/demo:q4", "x".repeat(200)]) assert.equal(named(model), 1, model)
    for (const model of ["a..b", "--x", "a b", "x".repeat(201)]) assert.equal(named(model), 0, model)
    const rows = models.withDownloads(stack(131072), downloads)
    assert.deepEqual(Array.from(rows, r => r.id), ["strata/q", "strata/kept", "ollama/a"])
    const row = rows[1]
    assert.equal(row.state, "downloaded")
    assert.equal(row.context, 32768)
    assert.equal(row.size, 2147483648)
    assert.deepEqual(Array.from(row.actions), ["replace"])
    for (const action of ["replace", "load", "remove", "launch"])
        assert.deepEqual(Array.from(models.managedCommand(row, action, "/kiln", "pi")), [])
    assert.equal(models.withDownloads(stack(262144), downloads)[1].context, 262144)
    assert.equal(models.withDownloads(stack(null), downloads)[1].context, 8192)
    const ollama = stack(8192).filter(r => r.runtime === "ollama")
    assert.equal(models.withDownloads(ollama, downloads).length, 1)
})

test("managed Pi and native OpenCode sessions use the Omarchy agent class", () => {
    const prefix = ["omarchy-launch-terminal", "--app-id=org.omarchy.agent", "-e", "/kiln"]
    const pi = {id: "strata/q", external: true, actions: ["launch"]}
    const native = listing(local)
    assert.deepEqual(Array.from(models.managedCommand(pi, "launch", "/kiln", "pi")), [...prefix, "pi", pi.id])
    assert.deepEqual(Array.from(models.managedCommand(native, "launch", "/kiln", "opencode")),
        [...prefix, "opencode", "omarchy/" + native.id])
})

test("Run keeps paired targets scoped to the chosen harness", () => {
    const launch = (row, harness) => Array.from(models.managedCommand(row, "launch", "/kiln", harness))
    const paired = network({...remote, paired: true})[1]
    assert.deepEqual(launch(paired, "opencode"), ["omarchy-launch-terminal", "--app-id=org.omarchy.agent",
        "-e", "/kiln", "opencode", "omarchy/" + remote.id])
    assert.deepEqual(launch(paired, "pi"), ["omarchy-agent", "--local-model", remote.id])
    assert.deepEqual(launch(paired, "other"), [])
    assert.deepEqual(launch({...paired, id: "another/" + recipe.id}, "opencode"), [])
    for (const row of [listing(null), listing({...local, unit: "inactive"}), ...network(remote)])
        for (const harness of ["opencode", "pi"]) assert.deepEqual(launch(row, harness), [])
})

test("widget accepts only structured update reports and keeps owner messages plain", () => {
    const update = {current: "1.3.0", latest: "1.4.0", available: true, owner: "use\nGit"}
    assert.equal(parse("release", update).owner, "use Git")
    assert.equal(parse("release", {...update, latest: null}), null)
    assert.equal(parse("release", {...update, available: "yes"}), null)
    assert.equal(parse("stack", {models: [], services: {}, update}).update.latest, "1.4.0")
})

test("bar memory totals count live local allocations once per endpoint", () => {
    const gib = 2 ** 30
    const model = {kind: "ollama", model: "demo", loaded: true, ram: gib, vram: 2 * gib,
        size: 100 * gib, ram_gib: 80, vram_gib: 42, port: 11434}
    const row = (runtime, extra = {}) => ({...model, runtime, id: runtime + "/demo", ...extra})
    const readings = (items, status = {}, memory = {}, errors = []) =>
        ({...models.modelMemory(parse("stack", {models: items, services: {}, errors}), {models: status}, memory)})
    const items = [row("one"), row("alias"), row("two", {port: 11435, vram: 0}), row("idle", {loaded: false, port: 1})]
    assert.deepEqual(readings(items), {ram: 2, vram: 2, partial: false})
    const complete = row("primary", {label: "M"})
    for (const label of ["A", "Z"]) {
        const missing = row("alias", {label, ram: null})
        assert.deepEqual(readings([complete, missing]), {ram: 1, vram: 2, partial: false})
        assert.deepEqual(readings([{...complete, vram: null}, missing]), {ram: 1, vram: 2, partial: false})
    }
    const nativeReading = recipes => ({...models.modelMemory({models: []},
        {models: {[recipe.id]: local}}, {[recipe.id]: 16.4}, recipes)})
    assert.deepEqual(nativeReading([recipe]), {ram: null, vram: 16.4, partial: true})
    assert.deepEqual(nativeReading([]), {ram: null, vram: null, partial: true})
    assert.deepEqual(readings([]), {ram: null, vram: null, partial: false})
    const native = {a: {...local, recipe: "a", memory_kind: "ram"}, b: {...local, recipe: "b", memory_kind: "vram"},
        c: {...local, recipe: "c", unit: "inactive"}, d: {...local, recipe: "d", kind: "image"}}
    assert.deepEqual(readings(items, native, {a: 4, b: 3, c: 100, d: 200}),
        {ram: 6, vram: 5, partial: true})
    assert.deepEqual(readings([row("one", {vram: -1, ram: "invalid"})]), {ram: null, vram: null, partial: true})
    assert.deepEqual(readings([row("one", {loaded: null})]), {ram: null, vram: null, partial: true})
    assert.deepEqual(readings(items, {}, {}, ["offline"]), {ram: 2, vram: 2, partial: true})
    assert.equal(models.modelMemory(null, null, {}).partial, true)
})

test("service catalog requires unique identities, a review token and usable settings", () => {
    const rows = ["strata", "ollama", "litellm", "open-webui"].map(id =>
        ({id, image: "demo\n1", state: "available", router: id !== "litellm"}))
    const data = {fresh: true, rows, token: "a".repeat(64), nvidia: true, problem: null,
        settings: {nvidia: false, port: 8080, context: "128k"}}
    const result = parse("services", data)
    assert.equal(result.rows[0].name, "Ollama")
    assert.equal(result.rows[0].image, "demo 1")
    for (const change of [{token: "bogus"}, {fresh: 1}, {settings: {}}, {rows: []},
        {rows: [...rows.slice(1), rows[1]]}, {rows: [{...rows[0], state: "unknown"}, ...rows.slice(1)]}])
        assert.equal(parse("services", {...data, ...change}), null)
    const strata = [{id:"custom",title:"Example"}]
    const selected = {...data, strata, settings:{...data.settings, model:"custom"}}
    assert.equal(parse("services", selected).strata[0].id, "custom")
    for (const bad of [[], [{}], [{id:"../bad",title:"Unsafe"}], [{id:"custom",title:""}]])
        assert.equal(parse("services", {...selected, strata:bad}), null)
    assert.equal(parse("services", {...data, settings: null}).settings, null)
})

test("service image offers follow the exact container and rollback survives a failed recreation", () => {
    const image = "ghcr.io/niko1221/strata:0.2.27-cuda13"
    const token = "b".repeat(64)
    const container = "a".repeat(12)
    const versions = ["0.2.31-cuda13", "0.2.30-cuda13"]
    const service = {id:container, image, running:true, health:"healthy"}
    const services = parse("stack", {models:[], services:{strata:service}}).services
    const offer = {image, token, container, versions}
    const data = {daily:false, due:false, offers:{strata:offer}, skipped:{}, rollbacks:{}}
    const rows = (patch, list = services) => models.imageRows(list, parse("images", {...data, ...patch}))
    assert.equal(rows({})[0].latest, versions[0])
    assert.equal(rows({skipped:{strata:versions[0]}})[0].latest, "")
    assert.equal(rows({skipped:{strata:versions[1]}})[0].latest, versions[0])
    assert.equal(rows({})[0].actions.at(-1), "images")
    assert.equal(models.managedCommand(rows({})[0], "images", "kiln").length, 0)
    assert.equal(services[0].actions.length, 1)
    for (const change of [{image:"other"}, {container:"c".repeat(12)}, {token:"short"}, {versions:["--apply"]}]) {
        assert.equal(rows({offers:{strata:{...offer,...change}}})[0].imageOffer, undefined)
    }
    const rollbacks = {strata:{previous:image, token, image:"ghcr.io/niko1221/strata:0.2.31-cuda13"}}
    const longImage = "custom.registry/" + "a".repeat(150) + ":1.0.0"
    const long = parse("stack", {models:[],services:{strata:{...service,image:longImage}}}).services
    const unsupported = {image:longImage, container, token, problem:"unsupportedImage",versions:[]}
    assert.equal(rows({offers:{strata:unsupported}},long)[0].imageOffer.problem, "unsupportedImage")
    assert.equal(rows({rollbacks},long)[0].rollback, undefined)
    assert.equal(rows({rollbacks})[0].rollback.tag,"0.2.27-cuda13")
    const missing = rows({rollbacks}, [])[0]
    assert.equal(missing.state, "failed")
    assert.equal(missing.rollback.tag, "0.2.27-cuda13")
    assert.deepEqual(Array.from(missing.actions), ["images"])
    assert.equal(rows({rollbacks:{strata:{...rollbacks.strata,previous:"--apply"}}}, []).length, 0)
    assert.equal(parse("images", {...data,daily:"yes"}), null)
    assert.equal(parse("images", {...data,skipped:null}), null)
    assert.equal(models.imageRows(services,null), services)
    const batch = models.imageBatch(rows({}))
    assert.equal(batch.length, 1)
    assert.equal(models.imageSummary(batch[0]), "Strata  0.2.27-cuda13 → 0.2.31-cuda13")
    assert.equal(models.imageBatch(rows({skipped:{strata:versions[0]}})).length, 0)
    assert.equal(models.imageBatch(rows({offers:{strata:{...offer,problem:"registryFailed"}}})).length, 0)
    assert.equal(models.imageBatch(rows({rollbacks}, [])).length, 0)
})

test("Auto groups variants without treating a different size or task as the same model", () => {
    const family = models.modelFamily
    assert.equal(family("Qwen3.8-FN-UD-IQ2_XS"), family("qwen3.8-flash-next-iq2_xs"))
    assert.equal(family("Mistral-5-Nano-Preview-MXFP4"), family("nemochonk-compact"))
    assert.equal(family("Qwen4-35B-A3B-NVFP4"), family("qwen4-35b-a3b-balanced"))
    assert.equal(family("Future-9B-UD-Q4_K_M"), family("future-9b:Q8_0"))
    for (const other of ["Future-19B", "Future-9B-Instruct", "vendor/Future-9B", "Future-9B-Code"])
        assert.notEqual(family("Future-9B"), family(other))
})

test("Auto matches exact endpoint and Basalt build on this GPU, with pins and installed fallbacks", () => {
    const rows = [{runtime:"strata", id:"strata/future-9b-compact", state:"loaded", name:"Display name"}]
    const gpu = {name:"Card", id:"GPU-1", engines:["basalt-rtx40", "basalt-ada"]}
    const name = "Future-9B-NVFP4"
    const pack = {name, installed:true}
    const record = (id, engine, rate) => ({id, settings:{engine}, gpu:gpu.name, rate})
    const history = [record(rows[0].id, "strata", 18), record("kiln-basalt/" + name, "basalt-ada", 42),
        record("kiln-basalt/" + name, "basalt-rtx40", 11)]
    const snapshot = {packs:[pack], gpu, installed:gpu.engines, history}
    const best = (pins = {}) => {
        const choices = models.automaticModels(models.engineChoices(rows, snapshot, pins))
        assert.equal(choices.length, 1)
        return choices[0]
    }
    assert.equal(best().source, "+basalt-ada")
    assert.equal(best({"future-9b":rows[0].id}).source, "strata")
    assert.equal(best({"future-9b":"missing/id"}).rate, 42)
    snapshot.installed = ["basalt-rtx40"]
    assert.equal(best().source, "strata")
    snapshot.installed = gpu.engines
    history.unshift(record("kiln-basalt/" + name,"basalt-ada",12))
    history.unshift({...record("kiln-basalt/" + name,"basalt-ada",100),gpu:"Other"})
    assert.equal(best().source, "strata")
    history.unshift({...record("kiln-basalt/" + name,"basalt-ada",100),gpu_id:"GPU-2"})
    assert.equal(best().source, "strata")
    snapshot.profiles = {["GPU-1/basalt-ada/" + name]:{kv:"int8"}}
    history.push({...record("kiln-basalt/" + name, "basalt-ada", 33), settings:{engine:"basalt-ada",kv:"int8"}})
    assert.equal(best().rate, 33)
    history.length = 0
    assert.equal(best().source, "strata")
    snapshot.active = {engine:"basalt-ada", model:name}
    rows.push({id:"kiln-basalt/" + name, runtime:"kiln-basalt", name, state:"loaded"})
    assert.equal(best({"future-9b":"+basalt-ada/" + name}).source, "kiln-basalt")
})

test("Auto downloads the largest variant that leaves memory to spare", () => {
    const sizes = {"Future-9B-NVFP4":["split", 30], "Future-9B-MXFP4":["split", 20], "Future-9B-MXFP8":["tight", 60], "Future-9B-FP16":["disk", 90]}
    const pick = names => {
        const packs = names.map(name => ({name, fit:sizes[name][0], size:sizes[name][1], installed:false}))
        return models.automaticModels(models.engineChoices([], {packs, gpu:{engines:["basalt-ada"]}}, {}))[0].id
    }
    assert.equal(pick(Object.keys(sizes)), "Future-9B-NVFP4")
    assert.equal(pick(["Future-9B-FP16", "Future-9B-MXFP8"]), "Future-9B-MXFP8")
    assert.equal(pick(["Future-9B-FP16"]), "Future-9B-FP16")
})

test("GGUF setup and the running model share a pin without offering Basalt for an adapter", () => {
    const snapshot = {gpu:{engines:["basalt"]}, packs:[], installed:["llama.cpp"], gguf:[{name:"Next-9B",installed:true}]}
    const pins = {"next-9b":"+llama.cpp/Next-9B"}
    const [setup] = models.engineChoices([], snapshot, pins)
    assert.equal(setup.source, "+llama.cpp")
    assert.ok(setup.pinned && setup.available)
    snapshot.active = {engine:"llama.cpp", model:"Next-9B"}
    const choices = models.engineChoices([{runtime:"kiln-llama", id:"kiln-llama/Next-9B", name:"Next-9B"}], snapshot, pins)
    assert.equal(choices.length, 1)
    assert.equal(choices[0].source, "kiln-llama")
    assert.ok(choices[0].pinned)
})

test("Auto names the first difference that decided the engine", () => {
    const choice = (source, extra = {}) => ({source, id:source, family:"next", key:source, rate:0, available:true, state:"setup",
        pinned:false, installed:true, fit:"gpu", size:1, ...extra})
    const why = (...rows) => {
        const [winner] = models.automaticModels(rows)
        return [winner.source, models.explainChoice(rows, winner)].join(" ")
    }
    const plain = choice("a")
    assert.equal(why(plain), "a only")
    assert.equal(why(plain, {...choice("other"), family:"else"}), "a only")
    assert.equal(why(plain, choice("b", {pinned:true})), "b pinned")
    assert.equal(why(choice("a", {available:false}), choice("b")), "b ready")
    assert.equal(why(plain, choice("b", {rate:9})), "b measured")
    assert.equal(why(choice("a", {rate:5}), choice("b", {rate:9}), choice("c")), "b faster")
    assert.equal(why(plain, choice("b", {state:"loaded"})), "b loaded")
    assert.equal(why(choice("a", {installed:false}), choice("b")), "b installed")
    assert.equal(why(choice("a", {fit:"disk"}), choice("b")), "b fit")
    assert.equal(why(plain, choice("b", {state:"ready"})), "b installed")
    assert.equal(why(choice("a", {fit:"gpu", size:1}), choice("b", {fit:"gpu", size:2})), "b fit")
    const disks = [choice("a", {fit:"disk", size:8}), choice("b", {fit:"disk", size:4})]
    assert.equal(why(...disks), "a first")
    assert.equal(why(...disks.reverse()), "b first")
    assert.equal(why(choice("a", {fit:""}), choice("b", {fit:"", size:2})), "a first")
    assert.equal(why(plain, choice("b")), "a first")
})

test("favorites and recent models lead without changing the automatic pick", () => {
    const rows = ["a", "b", "c", "d"].map(family => ({family}))
    const order = (favorites, recent) => models.arrange(rows, favorites, recent).map(c => c.family).join("")
    assert.equal(order([], []), "abcd")
    assert.equal(order(["d"], ["c", "d"]), "dcab")
    assert.equal(models.shelf("broken").length, 0)
    assert.equal(models.shelf(["a", 3]).join(), "a")
})
