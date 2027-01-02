pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Models.js" as Models

PanelKeyCatcher {
    id: root
    required property Engine backend
    required property Commons.Translations labels
    signal leave()
    signal setup(bool services)
    signal replaceModel(var target)
    implicitHeight: Style.space((memory.system ? 32 : 0) + (warning ? 36 : 0)
        + (page ? Math.min(640, 205 + choices.length * (page === "history" ? 72 : 42) + (reviewed ? 132 : 0))
            : 230 + 61 * 3 + (actions.length - 3) * 40 + (presets.length ? 38 : 0)))
    readonly property color ink: Commons.Color.popups.text
    readonly property color accent: Commons.Color.accent
    readonly property color quiet: Util.alpha(ink, 0.76)
    readonly property var names: ({"basalt":"Basalt", "basalt-ada":"Basalt Ada", "basalt-rtx40":"Basalt RTX40",
        "basalt-ampere":"Basalt Ampere", "basalt-ampere-sm80":"Basalt SM80", strata:"Strata", ollama:"Ollama",
        odysseus:"Odysseus", opencode:"OpenCode", pi:"Pi", webui:"Open WebUI", librechat:"LibreChat", lobehub:"LobeHub", anythingllm:"AnythingLLM"})
    readonly property var ports: ({odysseus:17011, webui:18080, librechat:13080, lobehub:13210, anythingllm:13001, custom:3000})
    property var snapshot: ({})
    property string source: ""
    property string modelId: ""
    property string client: ""
    property string page: ""
    property string problem: ""
    property string note: ""
    property int cursor: 0
    property int epoch: 0
    property var reviewed: null
    property var tuning: ({})
    property var pendingTuning: null
    property bool automatic: true
    readonly property var models: backend.stack ? Models.withDownloads(backend.stack.models, backend.downloads) : []
    readonly property var pins: {
        const value = preferences.text().trim()
        if (!value) return {}
        try {
            const data = JSON.parse(value)
            if (Models.object(data)) return data
        } catch (_) {}
        return null
    }
    FileView {
        id: preferences
        path: root.backend.home + "/.config/kiln/engine-pins.json"
        printErrors: false
        blockAllReads: true
        blockWrites: true
        onSaveFailed: root.problem = root.labels.t("saveFailed")
    }
    readonly property var candidates: Models.engineChoices(models, snapshot, pins || {})
    readonly property var recommended: Models.automaticModels(candidates)
    readonly property var favorites: Models.shelf((pins || {})["@favorites"])
    readonly property var recent: Models.shelf((pins || {})["@recent"])
    readonly property var listed: Models.arrange(recommended, favorites, recent)
    readonly property var presets: managed && !active ? (llama ? ["auto"] : ["auto","balanced","speed","quality","long"]) : []
    property real loaded: 0
    readonly property var current: candidates.find(c => c.source === source && c.id === modelId) || null
    readonly property var winner: current && recommended.find(c => c.family === current.family)
    readonly property bool downloaded: !!row && row.state === "downloaded"
    readonly property var card: snapshot.gpu || {}
    readonly property var memory: snapshot.memory || {}
    readonly property string warning: {
        const alert = (memory.warnings || [])[0]
        if (!alert || !["capped","thrashing","swapped","pressure"].includes(alert.code)) return ""
        const source = alert.engine === running && active ? active.engine : alert.engine || ""
        return tr("warn." + alert.code).arg(name(source)).arg(((alert.limit || 0) / 1024).toFixed(0))
    }
    readonly property var builds: (card.engines || []).concat(snapshot.gguf && snapshot.gguf.length ? ["llama.cpp"] : [])
    readonly property bool llama: engine === "llama.cpp" && managed
    readonly property string running: active ? Models.managedRuntime(active.engine) : ""
    readonly property var packs: llama ? snapshot.gguf || [] : snapshot.packs || []
    readonly property var history: snapshot.history || []
    readonly property var links: snapshot.frontends || {}
    readonly property var api: snapshot.gateway || {}
    readonly property var abilities: (snapshot.abilities || []).filter(a => ["listen","search","speak"].includes(a.name))
    readonly property var link: links[client] || null
    readonly property var active: snapshot.active || null
    readonly property bool managed: source.startsWith("+")
    readonly property string engine: managed ? source.slice(1) : source
    readonly property var row: models.find(m => m.id === modelId && m.runtime === source) || null
    readonly property var pack: packs.find(m => m.name === modelId) || null
    readonly property bool ready: !!pack && pack.installed && (snapshot.installed || []).includes(engine)
    readonly property bool speculative: managed && !!pack && !!pack.speculative && ["basalt-rtx40","basalt-ada"].includes(engine)
    readonly property bool extendedCache: speculative && engine === "basalt-rtx40"
    readonly property bool shared: source === "ollama" || source === "strata"
    readonly property bool linked: !!link && !link.pending && link.model === modelId
    readonly property bool busy: process.running || !!backend.pending
    readonly property string prompt: reviewed ? reviewed.action : ""
    readonly property var crowd: reviewed && reviewed.loaded || []
    readonly property var routes: ["engine", "model", "frontend"]
    readonly property var choices: menu(page)
    readonly property string primary: downloaded ? "replace" : managed ? (!ready ? "install" : active ? "switch" : "start")
        : client === "custom" ? (link && link.port === Number(port.text) ? "open" : "bookmark")
        : ports[client] ? (linked ? "open" : "connect") : "open"
    readonly property bool canRun: downloaded || (managed ? !!pack && (!active || ready) : client === "custom" || (!!row && (!link || linked)))
    readonly property var router: (snapshot.abilities || []).find(a => a.name === "route") || null
    readonly property var knowledge: snapshot.knowledge || {}
    readonly property var notes: ["index","unindex","remember","forget"]
    readonly property var gateway: backend.services.find(s => s.service === "litellm")
    readonly property bool needsRouter: shared || (!source && backend.services.some(s => ["ollama","strata"].includes(s.service)))
    readonly property bool offline: needsRouter && (!gateway || ["stopped","failed"].includes(gateway.state))
    readonly property string dependency: {
        const base = needsRouter ? "LiteLLM · " + (gateway ? labels.t(gateway.state) : tr("missing"))
            : llama || source === "kiln-llama" ? "CUDA 12.8 · systemd"
            : managed || active && source === running ? "CUDA 13 · systemd" : tr("direct")
        return !managed && ports[client] && client !== "custom" ? base + " · Docker" + extra(client) : base
    }
    readonly property string selectedKey: ({engine:automatic ? "@auto" : source,model:automatic && current ? current.family : modelId,frontend:client,tune:tuning.profile})[page] || ""
    blocked: port.activeFocus || entry.activeFocus
    onMoveRequested: (dx, dy) => move(dy || dx)
    onTabRequested: direction => move(direction)
    onActivateRequested: activate(cursor)
    onCloseRequested: back()
    onTextKey: key => {
        if (busy || reviewed) return
        if (key === "r") refresh()
        else if (key === "f") favorite(page === "model" && automatic ? listed[cursor] : current)
    }
    onVisibleChanged: if (!visible) { epoch++; reviewed = null }

    function tr(key) { return labels.t("studio." + key) }
    function name(key) { return names[key] || key }
    function clientName(key) { return names[key] || tr(key) }
    function size(bytes) { return (bytes / 1073741824).toFixed(2) + " GiB" }
    function context(value) { return value / 1024 + "k" }
    function windowName(value) { return value == null ? tr("auto") : value === 0 ? tr("off") : String(value) }
    function cacheName(value) {
        return value && value.endsWith("-stream") ? value.split("-")[0] + " · " + tr("stream") : value
    }
    function autotune() {
        run("tune", {engine:engine, model:modelId, context:tuning.context})
    }
    function acceleration(t) {
        return t.spec == null ? "" : tr("spec") + " " + windowName(t.spec)
    }
    function describe(t) {
        if (llama) return [context(t.context), acceleration(t)].filter(Boolean).join(" · ")
        return [context(t.context), cacheName(t.kv), t.reserve + " + " + t.ram + " MiB", acceleration(t)].filter(Boolean).join(" · ")
    }
    function extra(key) {
        return key === "odysseus" ? " + ChromaDB" : key === "librechat" ? " + MongoDB" : key === "lobehub" ? " + PostgreSQL + Redis" : ""
    }
    function open(id) {
        page = ""
        reviewed = null
        source = ""
        automatic = true
        pendingTuning = null
        modelId = id
        client = backend.preferredHarness
        cursor = 0
        note = ""
        forceActiveFocus()
        if (!busy) refresh()
    }
    function refresh() {
        backend.refresh()
        run("status", {})
    }
    function chooseModel(target) {
        if (!target) return
        automatic = true
        selectEngine(target.source, target.id)
    }
    function remember(key, list) {
        if (!pins) return problem = labels.t("saveFailed")
        preferences.setText(JSON.stringify(Object.assign({}, pins, {[key]: list})) + "\n")
    }
    function favorite(target) {
        if (!target) return
        const rest = favorites.filter(f => f !== target.family)
        remember("@favorites", rest.length < favorites.length ? rest : rest.concat(target.family))
    }
    function used() {
        if (current && pins) remember("@recent", [current.family].concat(recent.filter(f => f !== current.family)).slice(0, 5))
    }
    function shelfName(c) {
        return favorites.includes(c.family) ? "★" : recent.includes(c.family) ? tr("recent") : ""
    }
    function firstToken() {
        const id = managed ? Models.managedRuntime(engine) + "/" + modelId : modelId
        const run = history.find(h => h.id === id && h.prompt_rate > 0 && (!h.gpu_id || h.gpu_id === card.id))
        return run ? tr("firstToken").arg((2000 / run.prompt_rate).toFixed(1)) : ""
    }
    function progressNote(value) {
        const label = ["download","verify","load","unload","reconnect","restore","measure","index"].includes(value.stage) ? tr("stage." + value.stage) : value.stage
        if (!value.total) return label
        return label + "  " + (value.total < 1000 ? value.completed + " / " + value.total
            : Math.floor(100 * value.completed / value.total) + "% · " + size(value.total))
    }
    function pinModel() {
        if (!pins || !current) {
            problem = labels.t("saveFailed")
            return
        }
        const updated = Object.assign({}, pins)
        if (current.pinned) delete updated[current.family]
        else updated[current.family] = current.key
        preferences.setText(JSON.stringify(updated) + "\n")
        chooseModel(winner)
    }
    function selectEngine(key, id, retain = false) {
        source = key
        const options = modelOptions()
        const keep = (retain && !!id) || options.some(o => o.id === id)
        modelId = keep ? id : options.length ? options[0].id
            : active && key === running ? key + "/" + active.model : ""
        if (client === "console" && (!row || !row.console)) client = backend.preferredHarness
        if (managed) preset("balanced", true)
    }
    function preset(profile, restore = false) {
        const saved = (snapshot.profiles || {})[[card.id, engine, modelId].join("/")]
        if (llama) {
            tuning = restore && saved ? {profile:"custom", context:saved.context, port:saved.port, spec:saved.spec === 0 ? 0 : pack && pack.mtp || null}
                : {profile:"custom", context:32768, port:18091, spec:pack && pack.mtp || null}
            return
        }
        const contextLimit = pack && pack.context || 262144
        const p = {balanced:[65536,"int8",1536,8192], speed:[16384,"int8",768,4096],
            quality:[32768,"fp16",2048,8192], "long":[contextLimit,"k8v4",1024,8192]}[profile]
        tuning = restore && saved
            ? {profile:saved.profile, context:saved.context, kv:saved.kv, reserve:saved.reserve, ram:saved.ram, port:saved.port, spec:saved.spec ?? null}
            : {profile:profile, context:p[0], kv:p[1], reserve:p[2], ram:p[3], port:18091, spec:null}
    }
    function modelOptions() {
        return managed ? packs.map(p => ({id:p.name, title:p.name, detail:[p.installed ? tr("local") : size(p.size), fitName(p)].filter(Boolean).join(" · ")}))
            : models.filter(m => m.runtime === source).map(m => ({id:m.id, title:m.name, detail:m.context ? context(m.context) : labels.t(m.state)}))
    }
    function fitName(p) {
        return ["gpu","split","tight","disk"].includes(p.fit) ? tr("fit." + p.fit) : ""
    }
    function engineLabel(e) { return name(e.name === running && active ? active.engine : e.name) }
    function engineName(c) {
        const id = active && c.source === running ? active.engine : c.source.replace(/^\+/, "")
        return name(id)
    }
    function menu(key) {
        const option = (id, title, detail = "") => ({id:id, title:title, detail:detail})
        if (key === "engine") {
            const ids = [...new Set(models.map(m => m.runtime))]
            const modes = [option("@auto", tr("auto"), winner ? engineName(winner) : "")]
            if (current) modes.push(option("@pin", tr(current.pinned ? "unpin" : "pin"), engineName(current)))
            if (current) modes.push(option("@favorite", tr(favorites.includes(current.family) ? "unfavorite" : "favorite"), "F"))
            return modes.concat(ids.map(id => option(id, name(id), active && id === running ? name(active.engine) : name(models.find(m => m.runtime === id).kind))))
                .concat(builds.map((b, i) => option("+" + b, name(b), i ? tr("configure") : labels.t("recommended"))),
                        [option("services", "+ " + labels.t("addService"), "Ollama · Strata")])
        }
        if (key === "model") {
            return automatic ? listed.map(c => option(c.family, c.label, [shelfName(c), engineName(c), fitName(c)].filter(Boolean).join(" · "))) : modelOptions()
        }
        if (key === "frontend") {
            const ids = ["opencode", "pi"]
            if (row && row.console) ids.push("console")
            return ids.concat(Object.keys(ports)).map(id => option(id, clientName(id),
                links[id] ? "127.0.0.1:" + links[id].port : id === "custom" ? tr("external") : ports[id] ? "Docker" : tr("direct")))
        }
        if (key === "history") {
            return history.map(h => option(h.id, h.id, h.rate.toFixed(1) + " tok/s"))
        }
        if (key === "tune") {
            if (llama) return [option("auto", tr("auto")), option("context", tr("context"), context(tuning.context))]
                .concat(pack && pack.mtp ? [option("spec", tr("spec"), windowName(tuning.spec))] : [])
                .concat([option("port", tr("port"), String(tuning.port))])
            return ["auto","balanced","speed","quality","long"].map(id => option(id, tr(id), ""))
            .concat(speculative ? [option("spec", tr("spec"), windowName(tuning.spec))] : [])
            .concat(["context","kv","reserve","ram","port"].map(id => option(id, tr(id), id === "context" ? context(tuning.context)
                : id === "kv" ? cacheName(tuning.kv) : String(tuning[id]) + (["reserve","ram"].includes(id) ? " MiB" : ""))))
        }
        if (key === "gateway") {
            if (!api.enabled) return [option("on", tr("gateway.on"), "127.0.0.1:" + (api.port || 18100))]
            return [option("address", tr("gateway.address"), "http://127.0.0.1:" + api.port + "/v1"), option("key", tr("gateway.key"), "••••"),
                option("switch", tr("gateway.switch"), tr(api.switch ? "on" : "off"))]
                .concat(abilities.map(a => option(a.name, tr("ability." + a.name), a.installed ? tr("on") : size(a.size))),
                    [option("knowledge", tr("knowledge"), String((knowledge.folders || []).length + (knowledge.memories || []).length)), option("off", tr("gateway.off"))])
        }
        if (key === "knowledge") {
            return (knowledge.folders || []).map(f => option("unindex:" + f.path, Models.clean(f.path, 200), tr("files").arg(f.files) + (f.unread ? " · " + tr("unread").arg(f.unread) : "")))
                .concat((knowledge.memories || []).map(m => option("forget:" + m, Models.clean(m, 200), tr("memory"))))
        }
        if (key === "review") return [option("cancel",labels.t("cancel")), option("apply", tr(prompt))]
            .concat(crowd.length ? [option("unload", tr("unloadFirst"), crowd.join(", "))] : [])
        return []
    }
    function go(key) {
        page = key
        note = ""
        problem = ""
        cursor = Math.max(0, choices.findIndex(o => o.id === selectedKey))
        forceActiveFocus()
    }
    function back() {
        if (page) {
            const parent = page === "knowledge" ? "gateway" : notes.includes(prompt) ? "knowledge" : ""
            reviewed = null
            go(parent)
        } else leave()
    }
    function move(step) {
        const n = page ? choices.length : actions.length
        if (n) cursor = (cursor + n + step) % n
    }
    function change(key) {
        if (key === "auto") return autotune()
        const options = {context:[8192,16384,32768,65536,131072,262144].concat(pack && pack.context === 1048576 ? [524288,1048576] : []),
            kv:["int8","k8v4","fp16"].concat(!extendedCache ? [] : tuning.context > 32768
                ? ["q4_0","int8-stream","q4_0-stream"] : ["q4_0"]), reserve:[512,768,1024,1536,2048,4096,8192], ram:[2048,4096,8192,16384,32768],
            spec:llama && pack ? [0,pack.mtp] : [null,0,2,4,8], port:[18091,18092,18093,18094]}[key]
        if (!options) return preset(key)
        const next = Object.assign({}, tuning, {profile:"custom"})
        next[key] = options[(options.indexOf(tuning[key]) + 1) % options.length]
        if (!llama && next.context <= 32768 && next.kv.endsWith("-stream")) next.kv = next.kv.split("-")[0]
        tuning = next
    }
    readonly property var actions: {
        const items = ["model","engine", managed ? "tune" : "frontend", primary]
        if (managed && ready && !active) {
            if (!llama) items.push("optimize")
            if (pack.downloadable) items.push("install")
        }
        if (row && !downloaded) items.push("benchmark")
        items.push("history")
        items.push("gateway")
        if (router && client === "odysseus" && /(^|\/)ajax[^/]*$/i.test(modelId)) items.push("route")
        if (link && client !== "custom") items.push("disconnect")
        if (active) items.push("stop")
        if (managed && pack && pack.installed && !(active && active.model === modelId)) items.push("delete")
        return items
    }
    function activate(index) {
        if (busy) return
        if (!page) {
            const key = actions[index]
            if (!key || (key === primary && !canRun)) return
            if (routes.includes(key) || key === "history" || key === "tune" || key === "gateway") return go(key)
            if (key === "replace") return replaceModel(row)
            if (key === "route") return run("preview", {action:router.installed ? "disable" : "enable", engine:"route"})
            if (key === "open") {
                used()
                if (!link && client !== "console") return backend.launch(modelId, client)
                const value = client === "console" ? row.console : link.port
                if (Number.isInteger(value) && value > 0 && value <= 65535)
                    Util.execArgv(["xdg-open","http://127.0.0.1:" + value])
                return
            }
            const request = Object.assign({}, managed ? tuning : {}, {action:key, engine:engine, model:modelId})
            if (["connect","disconnect","bookmark"].includes(key)) {
                request.client = client
                request.port = Number(port.text)
            }
            run("preview", request)
            return
        }
        const item = choices[index]
        if (!item) return
        if (page === "tune") return change(item.id)
        if (page === "gateway") return manageApi(item.id)
        if (page === "knowledge") {
            const split = item.id.indexOf(":")
            return run("preview", {action:item.id.slice(0, split), text:item.id.slice(split + 1)})
        }
        if (page === "review") {
            const request = Object.assign({}, reviewed)
            delete request.loaded
            reviewed = null
            if (item.id === "apply") run("apply", request)
            else if (item.id === "unload") run("apply", Object.assign({}, request, {unload:true}))
        } else if (page === "engine") {
            if (item.id === "services") return setup(true)
            if (item.id === "@auto") chooseModel(winner || recommended[0])
            else if (item.id === "@favorite") favorite(current)
            else if (item.id === "@pin") {
                go("")
                return pinModel()
            } else {
                const matches = candidates.filter(c => c.source === item.id && current && c.family === current.family)
                const match = matches.find(c => c.id === modelId) || Models.automaticModels(matches)[0]
                automatic = false
                selectEngine(item.id, match ? match.id : "")
            }
        } else if (page === "model") {
            if (automatic) chooseModel(listed[index])
            else selectEngine(source, item.id)
        } else if (page === "frontend") {
            client = item.id
            port.text = String(link ? link.port : ports[client] || "")
        }
        go("")
    }
    function manageApi(id) {
        const ability = abilities.find(a => a.name === id)
        if (id === "knowledge") return go(id)
        if (ability) return run("preview", {action:ability.installed ? "disable" : "enable", engine:id})
        if (id === "address") Util.execArgv(["wl-copy", "--", "http://127.0.0.1:" + api.port + "/v1"])
        else if (id === "key") Util.execArgv(["sh", "-c", "\"$1\" gateway key | wl-copy --sensitive --trim-newline", "kiln", backend.cli])
        else return run("preview", id === "off" ? {action:"ungateway"}
            : {action:"gateway", port:api.port || 18100, switch:id === "switch" ? !api.switch : !!api.switch})
        note = tr("copied")
    }
    function add(text) {
        if (text) run("preview", {action:/^~?\//.test(text) ? "index" : "remember", text:text})
    }
    function lastChoice() {
        const last = api.last
        if (!api.enabled || !last || !last.model) return tr("gateway.hint")
        const known = (list, key, value) => list.includes(value) ? tr(key + "." + value) : ""
        return tr("gateway.last").arg(Models.clean(last.model, 80)).arg(known(["chat","code","tools","long","vision"], "task", last.task))
            .arg(known(["conversation","context","preferred","fastest","ready","available","requested"], "why", last.reason))
    }
    function run(mode, request) {
        problem = ""
        note = ""
        process.request = request
        process.generation = epoch
        process.mode = mode
        process.response = null
        process.command = [backend.cli,"studio",mode,"--data","-"]
        process.stdinEnabled = true
        if (mode === "apply") {
            backend.target = tr(request.action)
            backend.pending = "studio"
        }
        process.running = true
    }
    Process {
        id: process
        property int generation
        property var request
        property var response
        property string mode
        onStarted: {
            write(JSON.stringify(request))
            stdinEnabled = false
        }
        stdout: SplitParser {
            onRead: line => {
                try {
                    const value = JSON.parse(line)
                    process.response = value
                    if (value.stage && value.stage !== "done") {
                        root.note = root.progressNote(value)
                        root.loaded = value.total > 0 ? Math.min(1, value.completed / value.total) : 0
                    }
                } catch (_) { process.response = null }
            }
        }
        stderr: StdioCollector { id: errors; waitForEnd: true }
        onExited: function(code, status) {
            const applied = mode === "apply"
            root.loaded = 0
            if (applied) {
                root.backend.pending = ""
                root.backend.target = ""
            }
            if (!root.visible || generation !== root.epoch) {
                if (root.visible) root.refresh()
                return
            }
            if (code || status || !response) {
                root.problem = Models.clean(errors.text, 220) || root.labels.t("retry")
                root.note = ""
                if (applied) {
                    const message = root.problem
                    root.refresh()
                    root.problem = message
                }
            } else if (mode === "status") {
                root.snapshot = response
                if (response.problem) root.problem = Models.clean(response.problem, 220)
                const item = root.models.find(m => m.id === root.modelId) || root.models[0]
                const fallback = item ? item.runtime : root.active ? root.running : root.builds.length ? "+" + root.builds[0] : ""
                const selected = root.candidates.find(c => c.id === root.modelId)
                if (root.automatic && !root.source && root.recommended.length)
                    root.chooseModel(selected ? root.recommended.find(c => c.family === selected.family) : root.recommended[0])
                else root.selectEngine(root.source || fallback, root.modelId, !!root.source)
                const untuned = root.ready && root.managed && !root.active && !root.pendingTuning
                    && !(root.snapshot.profiles || {})[[root.card.id, root.engine, root.modelId].join("/")]
                if (root.pendingTuning && root.engine === root.pendingTuning.engine && root.modelId === root.pendingTuning.model)
                    root.tuning = root.pendingTuning
                root.pendingTuning = null
                if (untuned) root.autotune()
            } else if (mode === "tune") {
                const t = response.settings
                if (t && root.managed && request.engine === root.engine && request.model === root.modelId) {
                    root.tuning = root.llama ? {profile:"auto", context:t.context, port:t.port, spec:t.spec ?? null}
                        : {profile:"auto", context:t.context, kv:t.kv, reserve:t.reserve, ram:t.ram, port:t.port, spec:t.spec ?? null}
                    root.note = root.tr(response.measured ? "tuned.measured" : "tuned.estimated")
                }
            } else if (mode === "preview" && response.token) {
                root.reviewed = Object.assign({}, request, {token:response.token, loaded:(response.loaded || []).map(id => Models.clean(id, 80))})
                root.go("review")
            } else if (applied) {
                if (request.action === "install") root.pendingTuning = Object.assign({}, root.tuning, {engine:request.engine, model:request.model})
                if (["start","switch","connect"].includes(request.action)) root.used()
                if (["start","switch"].includes(request.action)) {
                    root.source = Models.managedRuntime(request.engine)
                    root.modelId = root.source + "/" + request.model
                } else if (request.action === "stop" && root.active && root.source === root.running) {
                    root.source = "+" + root.active.engine
                    root.modelId = root.active.model
                }
                if (["benchmark","optimize"].includes(request.action)) root.go("history")
                if (root.notes.includes(request.action)) {
                    entry.text = ""
                    root.go("knowledge")
                }
                root.refresh()
                root.note = root.tr("done")
            }
        }
    }

    function summary() {
        if (prompt === "stop") return name(active.engine) + " · " + active.model
        if (prompt === "disconnect") return clientName(client) + " · " + link.model
        if (prompt === "bookmark") return "http://127.0.0.1:" + reviewed.port
        if (prompt === "connect") {
            const router = process.response.router
            return clientName(client) + extra(client) + " · 127.0.0.1:" + reviewed.port + "\n" + modelId
                + (router ? " · " + router.model + (router.port ? " :" + router.port : "") : "")
        }
        if (prompt === "benchmark") return modelId
        if (prompt === "ungateway") return "kiln/auto"
        if (prompt === "gateway") return "kiln/auto · http://127.0.0.1:" + reviewed.port + "/v1\n" + tr("gateway.switch") + " · " + tr(reviewed.switch ? "on" : "off")
        const plan = process.response
        if (notes.includes(prompt))
            return Models.clean(plan.path || reviewed.text, 500) + (plan.files ? "\n" + tr("files").arg(plan.files) : "")
        if (prompt === "enable" || prompt === "disable")
            return tr("ability." + reviewed.engine) + " · " + size(plan.download || plan.size) + "\n" + tr("about." + reviewed.engine)
        if (prompt === "delete") return modelId + "\n" + size(plan.size)
        if (prompt === "switch") return name(active.engine) + " · " + active.model + "\n→ " + name(engine) + " · " + modelId + "\n" + [describe(tuning), firstToken()].filter(Boolean).join("\n")
            + (plan.links && plan.links.length ? "\n" + tr("relinks").arg(plan.links.map(clientName).join(", ")) : "")
        return name(engine) + " · " + modelId + "\n" + (prompt === "install"
            ? (plan.replace ? tr("damaged") + "\n" : "") + size(plan.download) + (llama ? "\n" : " + uv\n") + plan.build.split("/").pop() : [describe(tuning) + " · 127.0.0.1:" + tuning.port, firstToken()].filter(Boolean).join("\n"))
    }
    function routeTitle(key) {
        if (key === "replace") return labels.t("replace")
        if (key === "route") return tr("ability.route")
        if (key === "engine") return active && source === running ? name(active.engine) : engine ? name(engine) : tr("choose")
        if (key === "model") return managed ? modelId : row ? row.name : active && source === running ? active.model : tr("choose")
        if (key === "install" && pack && !pack.downloadable && (!llama || pack.installed)) return tr("engineOnly")
        if (key === "install" && ready) return tr("verify")
        if (key === "tune") return tr(tuning.profile)
        if (key === "frontend") return clientName(client)
        return tr(key)
    }
    function detail(key) {
        if (key === "engine" && current)
            return [current.pinned ? tr("pinned") : automatic && winner === current ? tr("auto") : tr("manual"),
                current.rate ? current.rate.toFixed(1) + " tok/s" : ""].filter(Boolean).join(" · ")
        if (key === "engine") return managed ? tr("configure") : active && source === running ? tr("local") : row && row.kind !== engine ? name(row.kind) : ""
        if (key === "model") return managed && pack ? [pack.installed ? tr("local") : size(pack.size), fitName(pack)].filter(Boolean).join(" · ") : row && row.context ? context(row.context) : ""
        if (key === "tune" && llama) return describe(tuning)
        if (key === "tune") return context(tuning.context) + " · " + cacheName(tuning.kv)
        if (key === "frontend") return client === "console" && row ? ":" + row.console : link ? ":" + link.port : ""
        if (key === "stop" && active) return active.model
        if (key === "disconnect") return clientName(client)
        if (key === "route") return router.installed ? tr("on") : size(router.size)
        if (key === "gateway") return api.enabled ? ":" + api.port : tr("off")
        if (key === "history") return history.length ? history[0].rate.toFixed(1) + " tok/s" : ""
        return ""
    }
    component Caption: Text {
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }
    component Small: Caption {
        color: root.quiet
        font.pixelSize: Style.font.bodySmall
    }
    component Tool: Button {
        foreground: root.ink
        verticalPadding: Style.space(5)
        horizontalPadding: Style.space(7)
        opacity: enabled ? 1 : 0.5
    }
    component Socket: Rectangle {
        required property bool filled
        width: Style.space(12)
        height: width
        radius: width / 2
        border.color: root.accent
        border.width: Style.space(2)
        color: filled ? root.accent : "transparent"
    }
    component Meter: ColumnLayout {
        id: meter
        required property string label
        required property string amount
        required property real free
        required property real total
        spacing: Style.space(4)
        RowLayout {
            Small { Layout.fillWidth: true; text: meter.label }
            Small { text: meter.amount }
        }
        Row {
            id: ticks
            Layout.fillWidth: true
            spacing: Style.space(2)
            Repeater {
                model: 40
                Rectangle {
                    required property int index
                    height: Style.space(5)
                    width: (ticks.width - 39 * ticks.spacing) / 40
                    color: meter.total > 0 && index < Math.round(40 * meter.free / meter.total) ? root.accent : Util.alpha(root.ink, 0.18)
                }
            }
        }
    }
    ColumnLayout {
        anchors.fill: parent
        spacing: Style.space(10)
        RowLayout {
            spacing: Style.space(10)
            Tool {
                iconText: ""
                tooltipText: root.labels.t("back")
                onClicked: root.back()
            }
            Caption {
                Layout.fillWidth: true
                font.pixelSize: Style.font.heading
                font.bold: true
                text: root.page ? root.tr(root.page) : root.labels.t("studio")
            }
            Tool {
                visible: !root.page
                text: "+ " + root.labels.t("addModel")
                enabled: !root.busy
                onClicked: root.setup(false)
            }
            Tool {
                visible: !root.page
                iconText: "󰑐"
                tooltipText: root.labels.t("refresh")
                iconSpinning: root.busy || root.backend.loading
                enabled: !root.busy
                onClicked: root.refresh()
            }
        }
        Meter {
            Layout.fillWidth: true
            visible: !!root.card.total
            label: [root.card.name || ""].concat((root.memory.engines || []).filter(e => e.vram > 0).map(e => root.engineLabel(e) + " " + (e.vram / 1024).toFixed(1))).join(" · ")
            free: root.card.free || 0
            total: root.card.total || 0
            amount: Number.isFinite(root.card.free) ? root.labels.t("freeVram").arg((root.card.free / 1024).toFixed(1)) : ""
        }
        Meter {
            Layout.fillWidth: true
            visible: !!root.memory.system
            label: ["RAM"].concat((root.memory.engines || []).map(e => root.engineLabel(e)
                + " " + (e.used / 1024).toFixed(1))).join(" · ")
            free: root.memory.system ? root.memory.system.available : 0
            total: root.memory.system ? root.memory.system.total : 0
            amount: root.tr("freeRam").arg((free / 1024).toFixed(1))
        }
        Small {
            Layout.fillWidth: true
            visible: !!root.warning
            wrapMode: Text.Wrap
            maximumLineCount: 2
            color: Commons.Color.urgent
            text: root.warning
        }
        RowLayout {
            visible: !!root.page && !root.reviewed
            spacing: Style.space(6)
            Repeater {
                model: 3
                RowLayout {
                    id: path
                    required property int index
                    readonly property string field: root.actions[index]
                    readonly property bool editing: root.page === field
                    Layout.fillWidth: true
                    Layout.preferredWidth: index === 0 ? 180 : 120
                    spacing: Style.space(6)
                    Socket { filled: path.editing }
                    Small {
                        Layout.fillWidth: true
                        text: root.routeTitle(path.field)
                        font.bold: path.editing
                        color: path.editing ? root.accent : root.ink
                        elide: Text.ElideMiddle
                    }
                    Rectangle {
                        visible: path.index < 2
                        implicitWidth: Style.space(13)
                        implicitHeight: 1
                        color: root.accent
                    }
                }
            }
        }
        Caption {
            visible: !!root.reviewed
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            font.bold: true
            maximumLineCount: 6
            text: root.reviewed ? root.summary() : ""
        }
        Small {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            maximumLineCount: 5
            text: root.reviewed ? root.tr(root.llama && ["start","switch","install"].includes(root.prompt) ? "review.llama." + root.prompt
                : root.prompt === "enable" && root.reviewed.engine === "route" ? "review.route"
                : root.prompt === "delete" && root.pack && !root.pack.downloadable ? "review.deleteLocal"
                : root.prompt === "install" && root.pack && !root.pack.downloadable ? "review.engineOnly" : "review." + root.prompt)
                : root.page === "gateway" ? root.lastChoice() : root.page === "knowledge" ? root.tr("knowledge.hint") : root.page === "tune" ? root.describe(root.tuning) : root.page === "history" ? root.tr(root.history.length ? "measured" : "noRuns")
                : root.page === "engine" && !root.builds.length ? root.tr("noGpu")
                : root.page === "engine" && root.winner ? root.tr("auto") + ": " + root.engineName(root.winner) + ". " + root.tr("because." + Models.explainChoice(root.candidates, root.winner))
                : root.page === "model" && !root.choices.length ? root.labels.t("noEngines") : ""
            visible: !!text
        }
        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.page ? root.choices.length : root.actions.length
            currentIndex: root.cursor
            highlightMoveDuration: 110
            highlightResizeDuration: 110
            onCountChanged: positionViewAtBeginning()
            delegate: Rectangle {
                id: tile
                required property int index
                readonly property bool chosen: index === root.cursor
                readonly property bool route: !root.page && index < 3
                readonly property bool measurement: root.page === "history"
                readonly property var record: measurement && root.history[index] || null
                readonly property var option: root.page && root.choices[index] || null
                readonly property string key: option ? option.id : root.actions[index] || ""
                readonly property bool primary: (!root.page && index === 3) || key === "apply"
                readonly property bool allowed: !root.busy && (root.page !== "" || index !== 3 || root.canRun)
                width: list.width
                height: Style.space(measurement ? 72 : route ? 61 : primary ? 48 : 40)
                color: Util.alpha(root.accent, (chosen || hover.hovered ? 0.11 : 0) + (primary ? 0.12 : 0))
                opacity: allowed ? 1 : 0.48
                border.width: chosen ? 1 : 0
                border.color: root.accent
                HoverHandler { id: hover; cursorShape: tile.allowed ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: tile.allowed; onTapped: root.activate(tile.index) }
                Item {
                    visible: tile.route
                    width: Style.space(32)
                    height: parent.height
                    x: Style.space(4)
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: tile.index === 0 ? parent.height / 2 : 0
                        height: tile.index === 1 ? parent.height : parent.height / 2
                        width: Style.space(2)
                        color: Util.alpha(root.accent, 0.6)
                    }
                    Socket { anchors.centerIn: parent; filled: tile.chosen }
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Style.space(tile.route ? 43 : 12)
                    anchors.rightMargin: Style.space(12)
                    spacing: Style.space(10)
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Style.space(3)
                        Small { visible: tile.route; text: tile.route ? root.tr(tile.key) : "" }
                        Caption {
                            Layout.fillWidth: true
                            font.bold: tile.primary || tile.route || tile.chosen
                            color: tile.primary ? root.accent : root.ink
                            text: tile.option ? tile.option.title : root.routeTitle(tile.key)
                            elide: Text.ElideMiddle
                        }
                        Small {
                            Layout.fillWidth: true
                            visible: !!tile.record
                            text: {
                                const h = tile.record
                                if (!h) return ""
                                const s = h.settings
                                return [root.name(s.engine),root.acceleration(s),s.kv,s.context ? root.context(s.context) : "",Math.round(h.ttft * 1000) + " ms",
                                    h.input + " → " + h.tokens].filter(Boolean).join(" · ")
                            }
                        }
                    }
                    Small {
                        visible: !!text
                        Layout.maximumWidth: list.width * 0.4
                        color: tile.record ? root.accent : root.quiet
                        text: tile.option ? tile.option.detail : root.detail(tile.key)
                    }
                    Socket { visible: !!tile.option && tile.key === root.selectedKey; filled: true }
                    Item {
                        visible: tile.route || tile.primary
                        implicitWidth: Style.space(18)
                        implicitHeight: implicitWidth
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: tile.primary
                            width: Style.space(16)
                            height: Style.space(2)
                            color: root.accent
                        }
                        Repeater {
                            model: 2
                            Rectangle {
                                required property int index
                                width: Style.space(9)
                                height: Style.space(2)
                                x: Style.space(7)
                                y: Style.space(8)
                                transformOrigin: Item.Right
                                rotation: index ? -45 : 45
                                color: root.accent
                            }
                        }
                    }
                }
                Rectangle {
                    visible: !!tile.record
                    anchors.bottom: parent.bottom
                    height: Style.space(3)
                    width: tile.record ? parent.width * tile.record.rate / Math.max(...root.history.map(h => h.rate)) : 0
                    color: root.accent
                }
            }
        }
        RowLayout {
            visible: !root.page && root.presets.length > 0
            spacing: Style.space(4)
            Repeater {
                model: root.presets
                Tool {
                    required property string modelData
                    Layout.fillWidth: true
                    text: root.tr(modelData)
                    selected: root.tuning.profile === modelData
                    enabled: !root.busy
                    onClicked: root.change(modelData)
                }
            }
        }
        ProgressTrack {
            Layout.fillWidth: true
            opened: root.backend.opened
            fraction: root.loaded
            visible: process.running && process.mode === "apply"
        }
        RowLayout {
            visible: !root.page && !root.managed && !!root.ports[root.client] && (!root.link || root.client === "custom")
            Small { text: root.tr("port") + "   127.0.0.1:" }
            TextInput {
                id: port
                Layout.preferredWidth: Style.space(72)
                font.family: Style.font.family
                font.pixelSize: Style.font.body
                color: root.accent
                enabled: !root.busy
                validator: IntValidator { bottom: 1024; top: 65535 }
                maximumLength: 5
                selectByMouse: true
                onAccepted: root.forceActiveFocus()
                Keys.onEscapePressed: root.forceActiveFocus()
            }
            Small { Layout.fillWidth: true; text: root.client === "custom" ? root.tr("external") : "Docker" + root.extra(root.client) }
        }
        Rectangle {
            visible: root.page === "knowledge"
            Layout.fillWidth: true
            implicitHeight: Style.space(40)
            color: "transparent"
            border.width: 1
            border.color: entry.activeFocus ? root.accent : Util.alpha(root.ink, 0.3)
            TextInput {
                id: entry
                anchors.fill: parent
                anchors.margins: Style.space(10)
                clip: true
                font.family: Style.font.family
                font.pixelSize: Style.font.body
                color: root.ink
                enabled: !root.busy
                maximumLength: 500
                selectByMouse: true
                verticalAlignment: TextInput.AlignVCenter
                onAccepted: root.add(text.trim())
                Keys.onEscapePressed: root.forceActiveFocus()
                Small {
                    anchors.fill: parent
                    verticalAlignment: Text.AlignVCenter
                    visible: !entry.text
                    text: root.tr("knowledge.add")
                }
            }
        }
        Rectangle { Layout.fillWidth: true; height: 1; color: Util.alpha(root.ink, 0.2) }
        RowLayout {
            visible: !root.page
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Style.space(3)
                Small { text: root.tr("requires") }
                Caption {
                    Layout.fillWidth: true
                    font.bold: true
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    text: root.dependency
                    color: root.offline ? Commons.Color.urgent : root.ink
                }
            }
            Tool {
                text: root.labels.t("services")
                bordered: true
                foreground: root.accent
                enabled: !root.busy
                onClicked: root.setup(true)
            }
        }
        Small {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            maximumLineCount: 4
            visible: !!text
            color: root.problem ? Commons.Color.urgent : root.quiet
            text: root.problem || (!root.page && root.active && root.source === root.running && !root.row && !root.busy ? root.tr("starting") : root.note) || (root.busy ? root.labels.t("loading")
                : root.page ? "" : root.link && root.link.pending ? root.tr("cleanup") : root.link && root.link.model && !root.linked ? root.tr("inUse") + " · " + root.link.model
                : root.managed && root.active && !root.ready ? root.tr("stopFirst") : "")
        }
    }
}
