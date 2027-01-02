function object(value) {
    return value !== null && typeof value === "object" && !Array.isArray(value)
}

function clean(value, limit) {
    return typeof value === "string"
        ? value.replace(/[\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/g, " ").trim().slice(0, limit || 120)
        : ""
}

function recipeId(id) {
    return typeof id === "string" && id.length <= 128 && /^[a-z0-9]+([.-][a-z0-9]+)*$/.test(id)
}

function modelName(name) {
    return typeof name === "string" && !name.includes("..") && /^[a-zA-Z0-9][a-zA-Z0-9_./:+-]{0,199}$/.test(name)
}

function hostName(host) {
    return typeof host === "string" && host.length <= 253 && host.split(".").every(function(part) {
        return /^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$/.test(part)
    })
}

function amount(value) {
    return Number.isFinite(value) && value >= 0 && value <= Number.MAX_SAFE_INTEGER ? value : null
}

function freeRam(text) {
    const available = /^MemAvailable:\s+(\d+) kB/m.exec(text)
    const reclaim = /^GPUReclaim:\s+(\d+) kB/m.exec(text)
    return available ? (Number(available[1]) + (reclaim ? Number(reclaim[1]) : 0)) / 1048576 : null
}

function parse(kind, text) {
    if (!text || text.length > 4194304) return null
    let data
    try {
        data = JSON.parse(text)
    } catch (e) {
        return null
    }
    if (kind === "services") return parseServices(data)
    if (kind === "stack") return parseStack(data)
    if (kind === "downloads") return parseDownloads(data)
    if (kind === "images") return parseImages(data)
    if (kind === "release") return parseRelease(data)
    if (kind === "list") {
        if (!Array.isArray(data) || data.length > 512) return null
        return data.filter(r => object(r) && r.kind === "text" && recipeId(r.id))
    }
    if (!object(data)) return null
    if (kind === "memory") return data
    if (!object(data.models) || Object.keys(data.models).length > 512) return null
    const units = ["installing", "active", "activating", "inactive", "failed", "deactivating", "removing"]
    for (const id of Object.keys(data.models)) {
        const m = data.models[id]
        if (!object(m) || !recipeId(m.recipe) || !units.includes(m.unit)) return null
        if (kind === "network") {
            if (!hostName(m.host) || !hostName(m.dns || m.host)
                || id !== m.host + "/" + m.recipe || id !== m.id) return null
        } else if (id !== m.recipe) return null
    }
    return data
}

function phase(m) {
    if (m.offline) return "offline"
    if (m.updating === true) return "updating"
    if (m.unit === "installing") {
        const step = (m.install || {}).phase
        if (step === "failed") return "failed"
        return step === "downloading" ? "downloading" : "waiting"
    }
    if (m.unit === "active") return m.sub_state && m.sub_state !== "running" ? "activating" : "running"
    if (m.unit === "inactive") return "stopped"
    return m.unit || "available"
}

function progress(m) {
    const p = (m.updating ? m.update_progress : m.install) || {}
    const total = amount(p.total_bytes)
    if (!total || p.phase !== "downloading") return null
    return { fraction: Math.min(1, (amount(p.done_bytes) || 0) / total), rate: amount(p.rate_bytes_s) }
}

function unavailableRecipe(r) {
    const reason = clean(r.reason, 300)
    const memory = /^needs (\d+(?:\.\d+)?) GiB GPU-addressable memory, this GPU has (\d+(?:\.\d+)?)$/.exec(reason)
    const runtime = /^runtime \S+ can't run on (\S+)$/.exec(reason)
    let state = "incompatible"
    if (memory) state = "gpuLimit"
    else if (runtime) state = "unsupported"
    return {
        incompatible: true, id: r.id, name: clean(r.name) || r.id, runtime: clean(r.runtime) || r.id,
        state: state,
        gpuNeeded: memory ? Number(memory[1]) : null,
        gpuTotal: memory ? Number(memory[2]) : null,
        device: runtime ? runtime[1] : "", reason: reason, actions: []
    }
}

function memoryKind(model, recipe) {
    const kind = model.memory_kind || (recipe && recipe.memory_kind)
    return kind === "ram" || kind === "vram" ? kind : null
}

function inventory(recipes, status, network, memory, free, pin, sharing) {
    const rows = []
    const models = status ? status.models : {}
    const catalog = Object.create(null)
    for (const r of recipes) catalog[r.id] = r

    function add(id, m, r, remote) {
        const state = phase(m)
        const installed = !!m.unit
        const kind = memoryKind(m, r)
        const held = kind && !remote && state === "running" ? amount(memory[id]) : null
        const needs = amount(r.ram_gib) ?? (r.memory_kind === "vram" ? null : amount(r.memory_gib))
        const setup = !installed || (m.unit === "installing" && state === "failed")
        const blocked = setup ? free !== null && needs !== null && needs > free : m.fits === false
        const actions = []
        if (remote) {
            if (state === "running") {
                if (m.paired === true) {
                    actions.push("launch")
                    if (pin !== id) actions.push("default")
                } else actions.push("pair")
            }
        } else if (sharing) {
            if (m.shared === true) actions.push("unshare")
            else if (network && network.can_share === true && state === "running") actions.push("share")
        } else if (setup) {
            if (!blocked && r.available === true) actions.push("setup")
            if (installed) actions.push("remove")
        } else if (m.unit === "installing" && !m.updating) {
            actions.push("remove")
        } else if (["running", "stopped", "failed"].includes(state)) {
            if (state === "running") actions.push("launch", "stop")
            else if (!blocked) actions.push("start")
            if (pin !== id) actions.push("default")
            if (m.update) actions.push("update")
            actions.push("remove")
        }
        rows.push({
            id: id, recipe: remote ? m.recipe : id, host: remote ? m.host : "",
            dns: remote ? m.dns || m.host : "", paired: m.paired === true,
            name: clean(m.name) || clean(r.name) || id, installed: installed,
            recommended: !remote && (r.best === true || status.best === id),
            pinned: pin === id, shared: m.shared === true, state: state,
            memory: held ?? amount(r.memory_gib), measured: held !== null,
            vram: kind === "vram",
            context: amount(m.ctx) ?? amount(r.context),
            speed: amount(m.decode_tok_s) ?? amount(r.decode_tok_s),
            download: setup ? amount(r.download_gib) : (amount((m.update || {}).download_bytes) || 0) / 1073741824,
            publisher: r.tier === "third-party" ? clean(r.publisher) : "",
            blocked: blocked, needs: needs, progress: progress(m),
            error: clean(m.error || (blocked && m.fit_reason) || (m.shared && status && status.share_error), 300),
            actions: actions
        })
    }

    if (status) {
        for (const id of Object.keys(models)) {
            const m = models[id]
            if (m.kind !== "text") continue
            if (sharing && !m.shared && phase(m) !== "running") continue
            add(id, m, catalog[id] || {}, false)
        }
        if (!sharing) {
            for (const id of Object.keys(catalog)) {
                if (!models[id] && catalog[id].available === true) add(id, {}, catalog[id], false)
            }
            if (!rows.length) {
                return Object.keys(catalog)
                    .filter(id => !models[id] && catalog[id].available === false)
                    .map(id => unavailableRecipe(catalog[id]))
                    .sort((a, b) => (a.gpuNeeded ?? Infinity) - (b.gpuNeeded ?? Infinity)
                        || Number(!!a.device) - Number(!!b.device) || a.id.localeCompare(b.id))
            }
        }
    }
    if (sharing && network) {
        for (const id of Object.keys(network.models)) {
            const m = network.models[id]
            if (m.kind === "text") add(id, m, {}, true)
        }
    }
    return rows.sort((a, b) => Number(b.installed) - Number(a.installed)
        || Number(b.recommended) - Number(a.recommended) || a.id.localeCompare(b.id))
}

function command(row, action) {
    if (!row || !row.actions.includes(action) || !recipeId(row.recipe)) return []
    if (row.host) {
        if (!hostName(row.host) || !hostName(row.dns) || row.id !== row.host + "/" + row.recipe) return []
        if (action === "pair") return ["omarchy-models", "pair", row.dns, row.recipe]
        if (action !== "launch" && action !== "default") return []
    } else if (row.id !== row.recipe) return []

    switch (action) {
    case "launch": return ["omarchy-agent", "--local-model", row.id]
    case "default": return ["omarchy-default-agent", "--select", "local", row.id]
    case "setup": return ["omarchy-models", "use", "--detach", row.recipe]
    case "update": return ["omarchy-models", "update", "--detach", row.recipe]
    case "unshare": return ["omarchy-models", "share", "--off", row.recipe]
    case "start":
    case "stop":
    case "remove":
    case "share": return ["omarchy-models", action, row.recipe]
    }
    return []
}

function parseRelease(data) {
    if (!object(data) || typeof data.available !== "boolean" || !clean(data.current)) return null
    const latest = clean(data.latest, 40)
    if (data.available && !latest) return null
    return { current: clean(data.current, 40), available: data.available, latest: latest, owner: clean(data.owner, 240) }
}

const serviceNames = {ollama: "Ollama", strata: "Strata", litellm: "LiteLLM", "open-webui": "Open WebUI"}

function parseImages(data) {
    if (!object(data) || typeof data.daily !== "boolean" || typeof data.due !== "boolean"
        || !object(data.offers) || !object(data.skipped) || !object(data.rollbacks)) return null
    const entries = {}
    const tag = v => typeof v === "string" && /^v?\d+\.\d+\.\d+(?:-[a-z0-9-]+)?$/.test(v) && v.length <= 64
    const token = v => typeof v === "string" && /^[a-f0-9]{64}$/.test(v)
    for (const name of Object.keys(serviceNames)) {
        const offer = data.offers[name]
        const undo = data.rollbacks[name]
        const item = {}
        if (object(offer) && token(offer.token) && typeof offer.container === "string"
            && typeof offer.image === "string" && Array.isArray(offer.versions) && offer.versions.every(tag)) {
            item.offer = offer
            item.skipped = tag(data.skipped[name]) ? data.skipped[name] : ""
        }
        if (object(undo) && token(undo.token) && typeof undo.previous === "string" && typeof undo.image === "string") {
            const previous = undo.previous.split(":").pop()
            if (tag(previous)) item.rollback = {tag:previous, token:undo.token, image:undo.image, previous:undo.previous}
        }
        entries[name] = item
    }
    return {daily:data.daily, due:data.due, entries:entries}
}

function imageRows(services, images) {
    if (!images) return services
    const result = []
    for (const name of Object.keys(serviceNames)) {
        const entry = images.entries[name]
        const service = services.find(s => s.service === name)
        if (!service && !entry.rollback) continue
        const row = service ? Object.assign({}, service) : {id:"service/" + name, service:name,
            name:serviceNames[name], image:clean(entry.rollback.image), state:"failed", actions:[]}
        const offer = entry.offer
        if (offer && offer.container === row.identity && offer.image === row.imageRef) {
            row.imageOffer = offer
            row.skipped = entry.skipped
            row.latest = offer.versions[0] !== row.skipped ? offer.versions[0] : ""
        }
        if (entry.rollback && (!service || row.imageRef === entry.rollback.image || row.imageRef === entry.rollback.previous))
            row.rollback = entry.rollback
        row.actions = row.actions.concat("images")
        result.push(row)
    }
    return result
}

function imageBatch(rows) {
    return rows.filter(row => row.latest && !row.imageOffer.problem && row.state !== "stopped")
        .map(row => ({service:row.service, image:row.imageRef, container:row.identity,
            tag:row.latest, token:row.imageOffer.token}))
}

function imageSummary(item) {
    return serviceNames[item.service] + "  " + item.image.split(":").pop() + " → " + item.tag
}

function parseServices(data) {
    if (!object(data) || typeof data.token !== "string" || !/^[a-f0-9]{64}$/.test(data.token)
        || typeof data.fresh !== "boolean" || typeof data.nvidia !== "boolean"
        || !Array.isArray(data.rows) || data.rows.length !== 4
        || !(data.problem === null || typeof data.problem === "string")) return null
    const strata = data.strata || []
    if (!Array.isArray(strata) || strata.some(m => !object(m) || !modelName(m.id) || !clean(m.title))) return null
    const settings = data.settings
    if (settings && settings.model !== undefined && !strata.some(m => m.id === settings.model)) return null
    if (settings !== null && (!object(settings) || typeof settings.nvidia !== "boolean"
        || (settings.qwen4 !== undefined && typeof settings.qwen4 !== "boolean")
        || !Number.isInteger(settings.port) || !["8k", "32k", "128k"].includes(settings.context))) return null
    const states = ["available", "healthy", "running", "starting", "unhealthy",
                    "stopped", "startRouter", "needsNvidia", "missingRouter", "undefinedService"]
    const rows = []
    for (const id of Object.keys(serviceNames)) {
        const row = data.rows.find(item => object(item) && item.id === id)
        if (!row || typeof row.router !== "boolean" || !states.includes(row.state)) return null
        rows.push({id: id, name: serviceNames[id], state: row.state, router: row.router, image: clean(row.image, 140)})
    }
    return {rows: rows, settings: settings, strata: strata, fresh: data.fresh, nvidia: data.nvidia,
            token: data.token, problem: clean(data.problem, 180), ram: amount(data.ram), gpu: amount(data.gpu)}
}

function serviceState(service) {
    if (!service.running) return "stopped"
    if (service.health === "healthy") return "healthy"
    return service.health === "unhealthy" ? "failed" : "running"
}

function modelState(loaded) {
    if (typeof loaded !== "boolean") return "available"
    return loaded ? "loaded" : "idle"
}

function parseStack(data) {
    if (!object(data) || !Array.isArray(data.models) || data.models.length > 512 || !object(data.services)) return null
    const models = []
    const services = []
    for (const name of Object.keys(serviceNames)) {
        const s = data.services[name]
        if (!object(s) || typeof s.running !== "boolean" || typeof s.id !== "string" || !/^[a-f0-9]{12,64}$/.test(s.id)) continue
        const actions = s.running ? ["stopService"] : ["startService"]
        if (name === "open-webui" && s.running && s.url) actions.unshift("webui")
        services.push({
            id: "service/" + name, service: name, identity: s.id, name: serviceNames[name], image: clean(s.image), imageRef: s.image,
            state: serviceState(s),
            health: clean(s.health), actions: actions
        })
    }
    const seen = new Set()
    for (const m of data.models) {
        if (!object(m) || !modelName(m.model) || typeof m.runtime !== "string" || !/^[a-z][a-z0-9-]{0,30}$/.test(m.runtime) || ["service", "omarchy"].includes(m.runtime)
            || m.id !== m.runtime + "/" + m.model || seen.has(m.id)) continue
        seen.add(m.id)
        const actions = ["launch"]
        const supported = Array.isArray(m.actions) ? m.actions : []
        const memoryAction = m.loaded ? "unload" : "load"
        if (typeof m.loaded === "boolean" && supported.includes(memoryAction)
            && ["ollama", "strata", "basalt", "basalt-rtx40", "basalt-ada", "basalt-ampere"].includes(m.kind))
            actions.push(memoryAction)
        if (m.kind === "ollama" && supported.includes("remove")) actions.push("remove")
        models.push({
            id: m.id, external: true, runtime: m.runtime, name: clean(m.label) || m.model,
            console: Number.isInteger(m.console) && m.console > 0 && m.console <= 65535 ? m.console : 0,
            kind: clean(m.kind), budgetRam: amount(m.ram_gib), budgetVram: amount(m.vram_gib),
            state: modelState(m.loaded),
            memoryKey: m.kind === "ollama" && Number.isInteger(m.port) && m.port > 0
                ? m.port + "/" + m.model : m.id,
            liveRam: amount(m.ram) === null ? null : m.ram / 1073741824,
            memory: amount(m.vram) === null ? null : m.vram / 1073741824,
            measured: true, vram: true, context: amount(m.context), quant: clean(m.quant, 24),
            size: amount(m.size), contention: m.contention === true, actions: actions
        })
    }
    models.sort((a, b) => Number(b.state === "loaded") - Number(a.state === "loaded")
        || Number(b.runtime === "strata") - Number(a.runtime === "strata") || a.name.localeCompare(b.name))
    const errors = Array.isArray(data.errors) ? data.errors.slice(0, 16).map(s => clean(s, 32)).join(", ") : ""
    const fallback = Array.isArray(data.routes) ? data.routes.filter(r => object(r) && Array.isArray(r.fallbacks)
        && r.fallbacks.length).map(r => clean(r.name, 48)).join(", ").slice(0, 160) : ""
    return { models: models, services: services, images: parseImages(data.images), errors: errors, fallback: fallback, update: parseRelease(data.update) }
}

function parseDownloads(data) {
    if (!Array.isArray(data) || data.length > 512) return null
    const part = v => typeof v === "string" && /^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,110}$/.test(v)
    return data.filter(m => object(m) && modelName(m.model) && part(m.family) && part(m.variant)
        && m.id === "strata/" + m.model && Array.isArray(m.contexts) && m.contexts.length
        && m.contexts.every(n => Number.isInteger(n) && n > 0))
        .map(m => ({id: m.id, model: m.model, name: clean(m.label) || m.model, family: m.family,
            variant: m.variant, size: amount(m.size), contexts: m.contexts.slice().sort((a, b) => a - b)}))
}

function withDownloads(models, downloads) {
    const index = models.findIndex(row => row.runtime === "strata")
    if (index < 0) return models
    const limit = models[index].context || 0
    const rows = downloads.filter(m => !models.some(row => row.id === m.id)).map(m => ({
        id: m.id, external: true, runtime: "strata", name: m.name, state: "downloaded",
        family: m.family, variant: m.variant, contexts: m.contexts,
        context: m.contexts.filter(n => n <= limit).pop() || m.contexts[0],
        size: m.size === null ? null : m.size * 1073741824, memory: null, actions: ["replace"]
    }))
    return models.slice(0, index + 1).concat(rows, models.slice(index + 1))
}

function modelMemory(stack, status, measurements, recipes = []) {
    const totals = {ram: null, vram: null, partial: !stack || !status || !!stack.errors}
    const readings = new Map()
    function add(kind, gib) {
        if (amount(gib) === null) totals.partial = true
        else totals[kind] = (totals[kind] || 0) + gib
    }
    for (const row of stack ? stack.models : []) {
        if (row.state === "available") totals.partial = true
        if (row.state !== "loaded") continue
        const sample = readings.get(row.memoryKey) || {}
        sample.ram = sample.ram ?? row.liveRam
        sample.vram = sample.vram ?? row.memory
        readings.set(row.memoryKey, sample)
    }
    for (const sample of readings.values()) {
        add("ram", sample.ram)
        add("vram", sample.vram)
    }
    for (const model of status ? Object.values(status.models) : []) {
        if (model.kind !== "text" || model.unit !== "active") continue
        const kind = memoryKind(model, recipes.find(r => r.id === model.recipe))
        if (kind) add(kind, measurements[model.recipe])
        totals.partial = true
    }
    return totals
}

function managedCommand(row, action, cli, harness) {
    if (!row || !row.actions.includes(action) || action === "replace") return []
    if (row.service) {
        if (action === "images") return []
        if (action === "webui") return [cli, "webui"]
        return [cli, action === "startService" ? "start" : "stop", row.service, "--expected-id", row.identity]
    }
    if (action === "launch") {
        if (harness !== "opencode" && harness !== "pi") return []
        if (!row.external) {
            const native = command(row, action)
            if (!native.length || harness === "pi") return native
        }
        return ["omarchy-launch-terminal", "--app-id=org.omarchy.agent", "-e", cli, harness, row.external ? row.id : "omarchy/" + row.id]
    }
    if (row.external) return action === "remove" ? [cli, "remove", row.id, "--yes"] : [cli, action, row.id]
    return command(row, action)
}

function modelFamily(name) {
    const base = name.toLowerCase().replace(/[-_:]+/g, "-")
        .replace(/-(?:ud-)?(?:i?q[1-8](?:-[01k])?(?:-x{0,2}[sml])?|(?:mx|nv|b)?fp(?:4|8|16)|compact|balanced|ultra)$/, "")
    return base.replace(/^qwen(\d+(?:\.\d+)?)-fn$/, "qwen$1-flash-next")
        .replace(/^(?:nemochonk|mistral-5-nano-preview)$/, "mistral-5-nano")
}

function managedRuntime(engine) {
    return engine === "llama.cpp" ? "kiln-llama" : "kiln-basalt"
}

function engineChoices(models, snapshot, pins) {
    const gpu = snapshot.gpu || {}
    const active = snapshot.active
    const installed = snapshot.installed || []
    const choices = []
    function add(source, id, label, state, available, build, kind, pack = {}) {
        const name = build ? id : id.slice(source.length + 1)
        const family = kind === "openai" ? "@" + id : modelFamily(name)
        const endpoint = build ? managedRuntime(build) + "/" + name : id
        const engine = build || (active && source === managedRuntime(active.engine) ? active.engine : "")
        const key = engine ? "+" + engine + "/" + name : id
        const runs = (snapshot.history || []).filter(h => h.id === endpoint && Number.isFinite(h.rate) && h.rate > 0
            && (h.gpu_id ? h.gpu_id === gpu.id : gpu.name && h.gpu === gpu.name)
            && (!engine || h.settings && h.settings.engine === engine))
        const profile = engine && (snapshot.profiles || {})[[gpu.id, engine, name].join("/")]
        const matched = profile && runs.find(h => ["kv", "context", "spec", "ram", "reserve"]
            .every(k => h.settings[k] === profile[k]))
        const rate = matched ? matched.rate : runs.length ? runs[0].rate : 0
        choices.push({source, id, label, family, key, rate, available, state,
            pinned: pins[family] === key, installed: !build || installed.includes(build), fit: pack.fit || "", size: pack.size || 0})
    }
    for (const m of models) add(m.runtime, m.id, m.name, m.state, true, "", m.kind)
    for (const [packs, builds] of [[snapshot.packs || [], gpu.engines || []], [snapshot.gguf || [], ["llama.cpp"]]]) {
        for (const pack of packs) for (const build of builds) {
            if (active && active.engine === build && active.model === pack.name
                && choices.some(c => c.key === "+" + build + "/" + pack.name)) continue
            add("+" + build, pack.name, pack.name, "setup", pack.installed && installed.includes(build), build, "", pack)
        }
    }
    return choices
}

function automaticModels(choices) {
    const best = new Map()
    for (const c of choices) {
        const previous = best.get(c.family)
        if (!previous || compareEngines(c, previous) > 0)
            best.set(c.family, c)
    }
    return Array.from(best.values())
}

function explainChoice(choices, winner) {
    const rivals = choices.filter(c => c.family === winner.family && c !== winner)
    if (winner.pinned) return "pinned"
    if (!rivals.length) return "only"
    const next = rivals.reduce((best, c) => compareEngines(c, best) > 0 ? c : best)
    if (winner.available !== next.available) return "ready"
    if (winner.rate !== next.rate) return next.rate ? "faster" : "measured"
    if ((winner.state === "loaded") !== (next.state === "loaded")) return "loaded"
    if (winner.installed !== next.installed) return "installed"
    return fitRank(winner) !== fitRank(next) || winner.size !== next.size ? "fit" : "first"
}

function shelf(value) {
    return Array.isArray(value) ? value.filter(v => typeof v === "string").slice(0, 50) : []
}

function arrange(choices, favorites, recent) {
    const place = c => favorites.includes(c.family) ? favorites.indexOf(c.family) - 100
        : recent.includes(c.family) ? recent.indexOf(c.family) - 50 : 0
    return choices.map((c, i) => [c, i]).sort((a, b) => place(a[0]) - place(b[0]) || a[1] - b[1]).map(p => p[0])
}

function fitRank(c) {
    return {disk: -2, tight: -1}[c.fit] || 0
}

function compareEngines(a, b) {
    return Number(a.pinned) - Number(b.pinned)
        || Number(a.available) - Number(b.available)
        || a.rate - b.rate
        || Number(a.state === "loaded") - Number(b.state === "loaded")
        || Number(a.installed) - Number(b.installed)
        || Number(a.state !== "setup" && a.state !== "downloaded") - Number(b.state !== "setup" && b.state !== "downloaded")
        || fitRank(a) - fitRank(b)
        || (a.fit && b.fit && a.fit !== "disk" ? a.size - b.size : 0)
}
