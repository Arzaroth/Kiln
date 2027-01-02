import QtQuick
import Quickshell
import qs.Commons
import "plugin"

Item {
    id: root
    Widget { id: widget }

    function find(item, predicate) {
        if (predicate(item)) return item
        for (const child of item.children) {
            const match = find(child, predicate)
            if (match) return match
        }
        return null
    }
    function check(ok, message) {
        if (!ok) throw new Error(message)
    }
    function click(text) {
        const button = find(widget, b => b.clicked && (b.text === text || b.tooltipText === text))
        check(button && button.enabled, "Missing action " + text)
        button.clicked()
    }

    Timer {
        id: driver
        interval: 30
        running: true
        property int stage: 0
        onTriggered: {
            try {
                root.drive(stage++)
                Qt.callLater(driver.start)
            } catch (error) {
                console.error(error, error.stack)
                Qt.exit(1)
            }
        }
    }

    function drive(stage) {
        const panel = find(widget, o => "backend" in o)
        const engine = panel.backend
        const info = find(widget, o => o.target === "arzaroth.kiln.info")
        const dialog = find(panel, o => "confirmText" in o && o.parent === panel)
        const query = kind => find(engine, o => o.kind === kind)
        const job = find(engine, o => "lastLine" in o)
        const progress = find(engine, o => o.watchChanges === true)
        const alpha = {recipe: "alpha", memory_kind: "ram", kind: "text", unit: "active", ctx: 8192, decode_tok_s: 9,
            update: {download_bytes: 4096}}
        const status = {vram_free_gib: 8, models: {alpha: alpha}}
        const recipes = [{id: "beta", kind: "text", available: true, download_gib: 3,
            best: true, tier: "third-party", publisher: "ACME"}]
        const peer = {id: "box/alpha", host: "box", dns: "box.example", recipe: "alpha", unit: "active", kind: "text"}
        function refresh() {
            query("stack").finish(null, 127)
            query("list").finish(recipes)
            query("status").finish(status)
            query("memory").finish({alpha: 2})
        }
        switch (stage) {
        case 0:
            check(!engine.loading && !engine.opened, "idle on construction")
            const manifest = find(engine, o => String(o.path).endsWith("/manifest.json"))
            manifest.contents = '{"version":"2.3.4","id":"arzaroth.kiln"}'
            manifest.loaded()
            check(!Quickshell.commands.length, "canonical widget stays idle")
            manifest.contents = '{"version":"2.3.4","id":"arzaroth.local-models"}'
            manifest.loaded()
            const migration = Quickshell.commands[0]
            check(Quickshell.commands.length === 1 && migration.length === 3 && migration[0] === "bash"
                && migration[1].endsWith("/.kiln-migrate.sh") && migration[2] === "--migrate-widget",
                "legacy widget starts detached migration")
            check(find(panel, o => o.text === "v2.3.4"), "version in empty header")
            check(JSON.parse(info.status()).version === "2.3.4", "running version")
            const icon = find(widget, o => "tooltipHovered" in o)
            let shown = ""
            widget.bar = {showTooltip: (item, text) => { shown = text }}
            icon.tooltipHovered = true
            check(!widget.opened && engine.sampling && shown.includes("loading"), "hover samples while closed")
            check(!query("network").running && !query("list").running, "no peer or catalog lookup")
            query("stack").finish({services: {}, models: []})
            query("status").finish({models: {cold: {kind:"text", recipe:"cold", unit:"active"}}})
            query("memory").finish({cold: 3})
            check(query("list").running && engine.sampling, "cold hover awaits missing memory metadata")
            query("list").finish([{kind:"text", id:"cold", memory_kind:"vram"}])
            check(!engine.sampling && shown.includes("vram 3.0") && shown.includes("ram ?"), "cold hover classification")
            icon.tooltipHovered = false
            icon.tooltipHovered = true
            query("stack").finish({services: {}, models: [{id:"ollama/test", model:"test", runtime:"ollama",
                loaded:true, ram:1073741824, vram:2147483648}]})
            query("status").finish(status)
            check(shown.includes("loading"), "await native measurement")
            query("memory").finish({alpha: 2})
            check(shown.includes("ram 3.0") && shown.includes("vram 2.0") && shown.includes("partialMemory"), "hover totals")
            icon.tooltipHovered = false
            icon.tooltipHovered = true
            query("stack").finish({services: {}, models: []})
            query("status").finish({models: {}})
            check(shown.includes("noLoadedModels"), "clear idle display")
            icon.tooltipHovered = false
            icon.tooltipHovered = true
            query("stack").finish({services: {}, models: [{id:"ollama/test", model:"test", runtime:"ollama",
                loaded:true, vram:1024}]})
            query("status").finish({models: {}})
            check(shown.includes("ram ?") && shown.includes("vram <0.1"), "unknown and tiny readings")
            icon.tooltipHovered = false
            icon.tooltipHovered = true
            query("stack").finish(null, 127)
            query("status").finish(null, 1)
            check(shown.includes("memoryUnknown"), "failed probes")
            icon.tooltipHovered = false
            info.refresh()
            check(engine.loading && !widget.opened, "refresh without opening")
            refresh()
            check(shown.includes("memoryUnknown"), "hover ended")
            find(widget, o => "pressed" in o).pressed()
            check(engine.loading, "open starts discovery")
            panel.textKey("r")
            refresh()
            break
        case 1:
            refresh()
            check(panel.current.pinned && engine.free === 5, "default and RAM")
            check(panel.facts(panel.current).includes("held"), "live measurement")
            check(panel.details(panel.current).includes("smallDownload"), "update size")
            panel.moveRequested(1, 0)
            check(panel.cursor === 1, "action navigation")
            panel.moveRequested(0, 1)
            check(panel.current.id === "beta" && panel.cursor === 0, "selection")
            panel.activateRequested(0)
            check(dialog.opened && dialog.selectedIndex === 0, "cancel selected")
            dialog.canceled()
            check(!engine.confirmation, "cancel")
            const trash = find(panel, b => b.clicked && b.visible && b.tooltipText === "remove")
            check(trash && trash.iconText && !find(panel, b => b.clicked && b.visible && b.text === "remove"),
                "remove appears on the row only")
            trash.clicked()
            check(panel.current.id === "alpha" && dialog.opened && dialog.selectedIndex === 0
                && dialog.message.includes("alpha") && dialog.message.includes("defaultWarning"), "clicked default model")
            dialog.canceled()
            check(!job.running && !engine.confirmation, "cancel row removal")
            panel.deleteRequested()
            check(dialog.message.includes("defaultWarning"), "removing default")
            dialog.confirmed()
            check(job.command.join(" ") === "omarchy-models remove alpha", "removal target")
            job.stdout.read("working")
            job.finish("refused", 1)
            check(engine.problem.includes("refused"), "error visible")
            check(!find(panel, b => b.clicked && b.tooltipText === "updates").enabled, "no updater without CLI")
            refresh()
            click("refresh")
            refresh()
            check(!engine.problem, "error cleared")
            progress.contents = JSON.stringify({models: {alpha: {recipe: "alpha", kind: "text", unit: "active", updating: true,
                update_progress: {phase: "downloading", rate_bytes_s: 1e6, total_bytes: 10, done_bytes: 2}}}})
            progress.fileChanged()
            check(panel.facts(panel.current).includes("rate"), "progress speed")
            check(panel.warning({error: "disk"}) === "disk", "failure")
            check(panel.warning({blocked: true, needs: 8}).includes("needs"), "insufficient RAM")
            check(panel.warning({blocked: true}) === "blocked", "fit")
            break
        case 2:
            engine.status = status
            click("network")
            query("network").finish({models: {"box/alpha": peer}, can_share: true})
            panel.moveRequested(0, 1)
            check(panel.details(panel.current) === "box.example/alpha", "peer DNS")
            check(!panel.actions.includes("remove"), "no removal on peers")
            break
        case 3:
            click("pair")
            check(dialog.message.includes("box.example/alpha"), "peer prompt")
            dialog.canceled()
            click("device")
            panel.tabRequested(1)
            check(engine.sharing, "tab")
            panel.textKey("r")
            query("network").finish({models: {}})
            refresh()
            panel.closeRequested()
            check(!widget.opened && !engine.sharing, "close")
            widget.toggle()
            refresh()
            break
        case 4:
            click("launch pi")
            check(!widget.opened && Util.launch.join(" ") === "omarchy-agent --local-model alpha", "Pi")
            widget.toggle()
            query("stack").finish(null, 127)
            query("list").finish([
                {kind: "text", id: "mini-cuda", runtime: "cuda", available: false,
                    reason: "needs 23.3 GiB GPU-addressable memory, this GPU has 16.0"},
                {kind: "text", id: "mini-gufo", runtime: "gufo", available: false,
                    reason: "runtime gufo can't run on nvidia-rtx4080-super"}
            ])
            query("status").finish({models: {}})
            break
        case 5:
            check(panel.noMatch && panel.actions.length === 0, "read-only catalog")
            check(panel.facts(panel.current) === "cuda", "runtime name")
            check(panel.details(panel.current) === "gpuReason 23.3 16.0", "total GPU capacity")
            panel.activateRequested(0)
            panel.deleteRequested()
            check(!engine.pending && !engine.confirmation, "no model operation")
            panel.moveRequested(0, 1)
            check(panel.details(panel.current).includes("nvidia-rtx4080-super"), "runtime reason")
            panel.textKey("r")
            refresh()
            check(!panel.noMatch && panel.ids.includes("alpha") && panel.actions.length > 0, "return to available models")
            engine.selectPage("models")
            panel.textKey("r")
            query("stack").finish({
                models: [{id: "strata/q", runtime: "strata", model: "q", kind: "strata", actions: ["load"], loaded: false, context: 131072, vram_gib: 14, ram_gib: 32},
                         {id: "ollama/demo:latest", runtime: "ollama", model: "demo:latest", kind: "ollama", actions: ["unload", "remove"],
                          loaded: true, quant: "Q4", size: 1073741824, vram: 1024, contention: true}],
                services: {ollama: {id: "aaaaaaaaaaaa", running: true, health: "healthy"},
                           litellm: {id: "bbbbbbbbbbbb", running: true, health: "healthy"}},
                routes: [{name:"mixed", fallbacks:["cloud"]}]
            })
            query("list").finish(recipes)
            query("status").finish(status)
            query("memory").finish({})
            break
        case 6:
            const result = JSON.parse(info.status())
            check(!result.loading && result.models === 2 && result.services === 2
                && result.recipes === 1 && result.rows === 2, "live counts")
            check(engine.modelsPage && panel.current.runtime === "ollama", "managed inventory")
            check(panel.facts(panel.current).includes("Q4") && panel.warning(panel.current), "GPU details")
            const load = find(panel, b => b.clicked && b.tooltipText === "load")
            const unload = find(panel, b => b.clicked && b.tooltipText === "unload")
            check(load && unload && load.visible && unload.visible, "both inline controls")
            check(!find(panel, b => b.clicked && b.visible && b.text === "unload"), "no duplicate footer action")
            progress.contents = JSON.stringify(status)
            load.clicked()
            check(job.command.slice(-2).join(" ") === "load strata/q" && panel.current.runtime === "strata", "load unselected model")
            const removeOllama = find(panel, b => b.clicked && b.visible && b.tooltipText === "remove")
            check(!unload.enabled && removeOllama && !removeOllama.enabled, "lock all row controls during load")
            job.finish("")
            removeOllama.clicked()
            check(dialog.opened && dialog.message.includes("ollama/demo:latest") && dialog.selectedIndex === 0,
                "Ollama row removal while Strata was selected")
            dialog.canceled()
            panel.moveRequested(0, 1)
            panel.moveRequested(-1, 0)
            check(load.selected, "keyboard cursor on row action")
            panel.moveRequested(0, -1)
            unload.clicked()
            check(job.command.slice(-2).join(" ") === "unload ollama/demo:latest", "unload target")
            job.finish("")
            panel.deleteRequested()
            check(dialog.message.includes("ollama/demo:latest"), "exact Ollama target")
            dialog.canceled()
            click("services")
            check(panel.current.service === "ollama", "services tab")
            panel.activateRequested(0)
            check(dialog.message.includes("ollama"), "stop service prompt")
            engine.stack.services[0].identity = "cccccccccccc"
            engine.confirm()
            check(!engine.pending, "changed container")
            panel.moveRequested(0, 1)
            check(panel.details(panel.current).includes("mixed"), "fallback risk")
            panel.tabRequested(1)
            check(panel.current.id === "alpha" && panel.actions[0] === "launch", "native OpenCode")
            panel.tabRequested(-1)
            check(engine.servicesPage, "reverse tab order")
            click("models")
            panel.moveRequested(0, 1)
            check(panel.actions.join(" ") === "launch load", "Strata controls")
            check(panel.details(panel.current).includes("strataFiles"), "Strata ownership")
            panel.deleteRequested()
            check(!dialog.opened && !engine.confirmation, "no Strata deletion")
            Util.launch = null
            panel.activateRequested(0)
            check(!Util.launch && job.command.slice(-2).join(" ") === "load strata/q", "wait for load")
            panel.moveRequested(0, -1)
            check(panel.current.runtime === "ollama", "change selection during load")
            job.finish("")
            check(Util.launch.join(" ") === "omarchy-launch-terminal --app-id=org.omarchy.agent -e /fake/.local/bin/kiln opencode strata/q", "managed OpenCode")
            widget.toggle()
            refresh()
            engine.stack = {models: [], services: []}
            panel.textKey("+")
            break
        case 7:
            const add = find(panel, o => "engines" in o)
            const lookup = find(add, o => o.objectName === "catalog")
            const transfer = find(add, o => o.objectName === "transfer")
            const confirm = find(add, o => "confirmText" in o)
            const field = find(add, o => o.objectName === "searchField")
            const tag = find(add, o => o.objectName === "modelTag")
            const review = {token: "plan", model: "test:4b", cache: 1, need: 6, disk: 4, heuristic: true,
                            free: {disk: 20, ram: 8, gpu: 10}, verdict: "gpuFit", alias: "kiln-test"}
            function press(label) {
                const b = find(add, o => o.clicked && o.text === label)
                check(b && b.enabled, "add button " + label)
                b.clicked()
            }
            check(panel.adding && lookup.running, "adding models")
            lookup.finish(["ollama", "strata"])
            press("ollama  ›")
            check(add.strata, "runtime picker")
            add.contextSize = 524288
            press("+")
            check(add.contextSize === 1048576, "Qwen4 context")
            add.contextSize = 8192
            press("strata  ›")
            press("Hugging Face")
            press("+")
            press("−")
            press("☐ addRoute")
            field.text = "demo"
            press("search")
            lookup.finish(["a/demo"])
            add.pick("a/demo")
            lookup.finish(["demo.gguf"])
            add.pick("demo.gguf")
            lookup.finish(review)
            check(add.review && add.webui, "model review")
            press("install")
            check(confirm.opened && confirm.selectedIndex === 0, "install defaults to cancel")
            confirm.canceled()
            check(!transfer.running, "cancel before applying")
            press("install")
            confirm.confirmed()
            check(transfer.running && JSON.parse(transfer.command[4]).token === "plan", "bound install")
            transfer.stdout.read('{"stage":"pulling","completed":12,"total":24}')
            check(add.fraction === 0.5, "transfer progress")
            press("cancel")
            check(transfer.sent === 15, "cancel signal")
            transfer.stderr.text = "canceled"
            transfer.finish("canceled", 1)
            press("retry")
            lookup.finish(review)
            check(!transfer.running, "retry requires review")
            add.back()
            add.back()
            lookup.finish(["a/demo"])
            add.back()
            press("GGUF")
            field.text = "/tmp/local.gguf"
            tag.text = "demo"
            press("preview")
            check(JSON.parse(lookup.command[6]).path === field.text, "local import")
            lookup.finish(null, 1)
            check(add.failure, "lookup failed")
            press("retry")
            lookup.finish(review)
            press("install")
            confirm.confirmed()
            transfer.stderr.text = ""
            transfer.finish("", 0)
            check(add.page === "done", "installed")
            press("models")
            check(!panel.adding, "back to list")
            refresh()
            const current = {current: "2.3.4", latest: "2.3.4", available: false}
            const newer = {current: "2.3.4", latest: "2.4.0", available: true}
            engine.stack = {models: [], services: [], update: newer}
            const upgrade = find(panel, b => b.clicked && b.text === "upgrade")
            const version = find(panel, b => b.clicked && b.tooltipText === "updates")
            check(upgrade && upgrade.visible && !engine.checked
                && find(panel, o => o.visible && o.text === "newVersion 2.4.0"), "cached release banner")
            engine.stack = {models: [], services: [], update: current}
            check(version.visible && version.text === "v2.3.4" && !upgrade.visible, "current release shows version only")
            check(!find(panel, b => b.visible && b.clicked && b !== version && b.tooltipText === "updates"),
                "no permanent header update action")
            version.clicked()
            check(!version.enabled && version.iconSpinning && query("release").command.join(" ").endsWith("kiln --check-update"),
                "explicit update check")
            query("release").finish(Object.assign({}, current, {latest: null}))
            check(find(panel, o => o.text === "noRelease"), "unpublished")
            click("updates")
            query("release").finish(current)
            check(engine.checked && !engine.confirmation, "no change")
            panel.textKey("u")
            query("release").finish(Object.assign({}, newer, {owner: "Git"}))
            check(!dialog.opened && !upgrade.visible && find(panel, o => o.visible && o.text === "newVersion 2.4.0\nGit"),
                "external owner instructions replace update button")
            click("updates")
            query("release").finish(newer)
            check(dialog.opened && dialog.selectedIndex === 0 && dialog.message.includes("2.4.0"), "confirm upgrade")
            dialog.canceled()
            check(!job.running && upgrade.visible, "cancel keeps release banner")
            upgrade.clicked()
            check(!upgrade.enabled && query("release").running && !job.running, "recheck before installing")
            query("release").finish(newer)
            engine.stack = {models: [], services: [], update: current}
            dialog.confirmed()
            check(!job.running, "ignore stale upgrade")
            click("updates")
            query("release").finish(newer)
            dialog.confirmed()
            check(!upgrade.enabled && upgrade.text === "updating"
                && job.command.join(" ") === "/fake/.local/bin/kiln --update", "self-update command")
            job.finish("Kiln 2.4.0")
            refresh()
            break
        case 8:
            const setup = find(panel, o => "catalog" in o && "confirmation" in o)
            const fetch = find(setup, o => o.objectName === "serviceCatalog")
            const deploy = find(setup, o => o.objectName === "serviceInstall")
            const port = find(setup, o => o.objectName === "webPort")
            const modal = find(setup, o => "confirmText" in o)
            const serviceRows = ["ollama", "strata", "litellm", "open-webui"].map(id =>
                ({id, image:"demo:1", state:"available", router:id !== "litellm"}))
            const services = {fresh:true, nvidia:true, ram:16, gpu:8, token:"a".repeat(64), problem:null,
                strata:[{id:"flash",title:"Flash Next"},{id:"compact",title:"Qwen4 35B · Compact"},
                    {id:"new-variant",title:"Other · Variant"}],
                settings:{nvidia:false, port:8080, context:"128k",model:"flash"}, rows:serviceRows}
            engine.stack = {models: [], services: [], errors:""}
            check(!engine.managed, "first run without a stack")
            click("+ addService")
            check(fetch.running && fetch.command.join(" ").endsWith("services list"), "load service catalog")
            fetch.finish(services)
            check(setup.row.id === "ollama" && !setup.nvidia, "CPU by default")
            click("NVIDIA CDI")
            click("deploy")
            check(modal.opened && modal.selectedIndex === 0 && modal.message.includes("includeRouter")
                && modal.message.includes("NVIDIA"), "review dependency and device")
            modal.canceled()
            check(!deploy.running && !modal.opened, "decline deployment")
            setup.select(1)
            click("‹")
            check(JSON.parse(setup.request()).model === "new-variant", "local Strata choice")
            click("›")
            click("›")
            click("32k")
            setup.review()
            check(modal.message.includes("Qwen4 35B") && JSON.parse(setup.confirmation).model === "compact", "review Qwen4 Compact")
            check(modal.message.includes("32k") && modal.message.includes("strataDownload"), "Strata download warning")
            modal.canceled()
            setup.select(3)
            port.text = "22"
            setup.review()
            check(!modal.opened, "reject low port")
            port.text = "9001"
            setup.review()
            check(modal.message.includes("127.0.0.1:9001"), "review local binding")
            port.text = "9002"
            modal.confirmed()
            check(!deploy.running, "changed port invalidates confirmation")
            setup.review()
            modal.confirmed()
            const payload = JSON.parse(deploy.command[4])
            check(payload.port === 9002 && payload.service === "open-webui" && payload.token === services.token,
                "confirmed deployment command")
            setup.review()
            setup.start()
            check(engine.pending === "deploy" && !fetch.running && !modal.opened, "only one install")
            deploy.stdout.read("malformed")
            deploy.stdout.read('{"stage":"pullImage","service":"litellm"}')
            check(setup.progress.name === "LiteLLM", "dependency progress")
            find(setup, b => b.clicked && b.text === "hideService").clicked()
            check(!widget.opened && deploy.running, "hide keeps job running")
            deploy.stdout.read('{"stage":"healthCheck","service":"open-webui"}')
            deploy.stdout.read('{"stage":"healthy","service":"open-webui"}')
            deploy.finish("")
            check(setup.finished && !engine.pending && setup.progress.stage === "healthy", "completed install")
            refresh()
            widget.toggle()
            refresh()
            find(setup, b => b.clicked && b.text === "services").clicked()
            check(!panel.addingService, "return to service list")
            engine.stack = {models: [], services: [], errors:""}
            panel.textKey("s")
            fetch.finish(null, 1)
            check(!!setup.failure, "catalog failure")
            find(setup, b => b.clicked && b.text === "retry").clicked()
            fetch.finish(Object.assign({}, services, {problem:"No Docker", gpu:null, nvidia:false}))
            check(!setup.allowed, "Docker prerequisite")
            setup.start()
            fetch.finish(Object.assign({}, services, {nvidia:false, settings:{nvidia:true, port:8080, context:"128k"}}))
            check(!setup.allowed && setup.nvidia, "preserve configured acceleration")
            click("CPU")
            check(setup.allowed && !setup.nvidia, "explicit CPU fallback")
            find(setup, b => b.clicked && b.iconSpinning !== undefined && b.iconText).clicked()
            fetch.finish(Object.assign({}, services, {fresh:false, settings:null,
                rows:serviceRows.map(r => Object.assign({}, r, {state:"healthy"}))}))
            setup.review()
            check(!modal.opened && !setup.allowed, "existing containers are protected")
            setup.start()
            fetch.finish(Object.assign({}, services, {fresh:false, settings:null}))
            setup.select(2)
            setup.review()
            check(modal.message.includes("customStack"), "custom Compose notice")
            modal.confirmed()
            deploy.finish("pull failed", 1)
            check(setup.failure === "pull failed" && !engine.pending, "startup failure")
            refresh()
            setup.back()
            break
        case 9:
            const imageView = find(panel, o => "versions" in o && "rollback" in o)
            const imageJob = find(imageView, o => o.objectName === "imageInstall")
            const decision = find(imageView, o => "confirmText" in o)
            const imageQuery = query("images")
            const installed = {id:"aaaaaaaaaaaa", image:"ollama/ollama:0.40.21", running:true, health:"healthy"}
            const cache = {daily:true, due:true, offers:{}, skipped:{}, rollbacks:{}}
            const offer = {image:installed.image, container:installed.id, token:"a".repeat(64), versions:["0.41.2","0.41.1"]}
            const inventory = {models:[], services:{ollama:installed}, images:cache}
            function finishInventory() {
                query("stack").finish(inventory)
                query("list").finish([])
                query("status").finish({models:{}})
            }
            cache.daily = false
            engine.refresh()
            finishInventory()
            check(!imageQuery.running, "manual checks stay idle")
            cache.daily = true
            cache.due = false
            engine.refresh()
            finishInventory()
            check(!imageQuery.running, "daily check not due")
            engine.failure = "service failed"
            cache.due = true
            engine.refresh()
            finishInventory()
            check(engine.failure === "service failed", "automatic check preserves job failure")
            engine.failure = ""
            engine.imageAttempt = 0
            engine.refresh()
            finishInventory()
            check(!imageQuery.again, "no duplicate automatic check")
            click("services")
            check(imageQuery.running && imageQuery.command.join(" ").endsWith("images check"), "opted-in check")
            cache.due = false
            cache.offers.ollama = offer
            imageQuery.finish(cache)
            check(panel.current.latest === "0.41.2", "latest version on service row")
            click("daily")
            check(job.command.slice(-2).join(" ") === "images manual", "disable background checks")
            cache.daily = false
            job.finish("")
            finishInventory()
            panel.textKey("d")
            check(job.command.slice(-2).join(" ") === "images daily", "enable checks")
            job.finish("")
            finishInventory()
            click("checkImages")
            imageQuery.finish(null, 1)
            check(engine.imageProblem.includes("Kiln"), "report check failure")
            panel.textKey("i")
            imageQuery.finish(cache)
            panel.moveRequested(-1, 0)
            panel.activateRequested(0)
            check(imageView.visible && imageView.tag === "0.41.2", "open image versions by keyboard")
            function imageClick(text) {
                const b = find(imageView, o => o.clicked && o.text === text)
                check(b && b.enabled, "image action " + text)
                b.clicked()
            }
            imageClick("skip")
            check(job.command.slice(-4).join(" ") === "ollama 0.41.2 --token " + offer.token, "skip exact version")
            cache.skipped.ollama = "0.41.2"
            job.finish("")
            finishInventory()
            check(imageView.skipped && !panel.current.latest, "skip hides badge")
            imageClick("unskip")
            check(job.command.includes("unskip"), "restore notifications")
            cache.skipped = {}
            job.finish("")
            finishInventory()
            imageView.choose(1)
            offer.versions.unshift("0.42.0")
            engine.refresh()
            finishInventory()
            check(imageView.tag === "0.41.1" && imageView.index === 2, "selection follows tag after refresh")
            imageClick("imageUpdate")
            engine.imageAttempt = 0
            cache.daily = true
            cache.due = true
            engine.refresh()
            finishInventory()
            check(!imageQuery.running, "no scheduled checks during review")
            cache.due = false
            check(decision.opened && decision.selectedIndex === 0 && decision.message.includes("0.41.1")
                && decision.message.includes("migrationWarning"), "review selected version and migration risk")
            decision.canceled()
            check(!imageJob.running, "cancel image update")
            imageView.review(false)
            offer.token = "b".repeat(64)
            engine.refresh()
            finishInventory()
            decision.confirmed()
            check(!imageJob.running && imageView.failure === "imageChanged", "reject stale confirmation")
            find(imageView, b => b.clicked && b.tooltipText === "checkImages").clicked()
            imageQuery.finish(cache)
            check(!imageView.failure, "clear stale confirmation error on retry")
            imageView.review(false)
            const confirmHeight = imageView.implicitHeight
            decision.confirmed()
            check(imageJob.command.slice(1).join(" ") === "images update ollama 0.41.1 --token " + offer.token + " --apply",
                "checked image command")
            const imageTrack = find(imageView, o => o.objectName === "track")
            check(imageTrack.moving && find(imageView, o => o.visible && o.text === "checking"),
                "show activity before the first image event")
            imageJob.stdout.read('{"service":"ollama","stage":"pullImage"}')
            check(imageView.implicitHeight < confirmHeight && find(imageView, o => o.visible && o.text === "pullImage"),
                "shrink the pull view to its contents")
            imageClick("hideService")
            check(!imageTrack.moving && imageJob.running, "hide pauses animation without stopping the pull")
            offer.versions = ["0.42.0"]
            widget.toggle()
            finishInventory()
            check(imageTrack.moving && imageView.tag === "0.42.0"
                && find(imageView, o => o.visible && o.text === "0.40.21 → 0.41.1"),
                "keep the confirmed tags when offers change during a pull")
            imageJob.stdout.read("bad")
            imageJob.stdout.read('{"service":"ollama","stage":"healthCheck"}')
            check(imageView.stage === "healthCheck" && !imageView.canUpdate, "lock controls during update")
            imageJob.finish("container failed", 1)
            check(!imageTrack.visible && !imageTrack.moving, "stop image activity after failure")
            cache.offers = {}
            cache.rollbacks.ollama = {token:"c".repeat(64), image:"ollama/ollama:0.41.1", previous:installed.image}
            inventory.services = {}
            finishInventory()
            check(imageView.failure.includes("failed") && engine.servicesPage, "rollback after disappearing container")
            imageClick("previousImage 0.40.21")
            check(decision.selectedIndex === 0 && decision.message.includes("confirm.rollbackImage"), "confirm rollback")
            inventory.services = {ollama:installed}
            engine.refresh()
            finishInventory()
            decision.confirmed()
            check(!imageJob.running && imageView.failure === "imageChanged", "rollback identity changed")
            inventory.services = {}
            engine.refresh()
            finishInventory()
            imageClick("previousImage 0.40.21")
            decision.confirmed()
            check(imageJob.command.join(" ") === engine.cli + " images rollback ollama 0.40.21 --token "
                + cache.rollbacks.ollama.token + " --apply", "exact rollback arguments")
            check(imageTrack.moving && find(imageView, o => o.visible && o.text === "0.41.1 → 0.40.21"),
                "show the saved rollback target")
            imageJob.stdout.read('{"service":"ollama","stage":"healthy"}')
            imageJob.finish("rollback failed", 1)
            finishInventory()
            check(!engine.pending && imageView.failure.includes("failed") && !imageView.stage, "failed rollback supersedes progress")
            imageClick("previousImage 0.40.21")
            decision.confirmed()
            imageJob.stdout.read('{"service":"ollama","stage":"healthy"}')
            imageJob.finish("")
            inventory.services = {ollama:installed}
            cache.rollbacks = {}
            finishInventory()
            check(!engine.pending && imageView.stage === "healthy", "rollback complete")
            check(!imageTrack.visible && !imageTrack.moving, "stop image activity after success")
            find(imageView, b => b.clicked && b.tooltipText === "checkImages").clicked()
            imageQuery.finish(cache)
            check(!imageView.stage, "clear terminal progress on recheck")
            imageClick("‹ back")
            check(!panel.updatingImage, "return to services")
            break
        case 10:
            click("versions")
            check(query("images").running && panel.updatingImage, "row checks when uncached")
            query("images").finish({daily:false,due:false,offers:{},skipped:{},rollbacks:{}})
            const versionsPage = find(panel, o => "versions" in o && "rollback" in o)
            find(versionsPage, b => b.clicked && b.tooltipText === "checkImages").clicked()
            const currentImage = panel.current.image
            query("images").finish({daily:false,due:false,offers:{ollama:{image:currentImage,
                container:panel.current.identity,token:"a".repeat(64),versions:["0.42.0","0.41.2"]}},skipped:{},rollbacks:{}})
            break
        case 11:
            click("0.41.2")
            check(find(panel, o => "versions" in o && "rollback" in o).tag === "0.41.2", "version by mouse")
            click("‹ back")
            check(!panel.updatingImage, "hide image versions")
            const batchView = find(panel, o => "canBatch" in o)
            const batchJob = find(batchView, o => o.objectName === "imageInstall")
            const batchDialog = find(batchView, o => "confirmText" in o)
            const candidates = [
                {service:"ollama", image:"ollama/ollama:0.40.21", container:"a".repeat(12), tag:"0.41.2", token:"a".repeat(64)},
                {service:"strata", image:"ghcr.io/niko1221/strata:0.2.27-cuda13", container:"b".repeat(12),
                    tag:"0.2.31-cuda13", token:"b".repeat(64)}
            ]
            const statusData = {models:[], services:{}, images:{daily:false, due:false, offers:{}, skipped:{}, rollbacks:{}}}
            for (const item of candidates) {
                statusData.services[item.service] = {id:item.container, image:item.image, running:true}
                statusData.images.offers[item.service] = {image:item.image, container:item.container,
                    versions:[item.tag], token:item.token}
            }
            function reloadBatch() {
                engine.refresh()
                query("stack").finish(statusData)
                query("list").finish([])
                query("status").finish({models:{}})
            }
            reloadBatch()
            click("updateAll (2)")
            check(batchDialog.opened && batchDialog.selectedIndex === 0 && batchDialog.message.includes("migrationWarning")
                && batchDialog.message.includes("0.40.21 → 0.41.2") && batchDialog.message.includes("Strata"), "batch review")
            batchDialog.canceled()
            check(!panel.updatingImage && !batchJob.running, "cancel batch")
            panel.textKey("a")
            statusData.images.offers.strata.token = "c".repeat(64)
            reloadBatch()
            batchDialog.confirmed()
            check(batchView.updates.length === 2 && !batchJob.running && batchView.failure === "imageChanged",
                "reject changed token even with identical service names and tags")
            batchView.back()
            statusData.images.offers.strata.token = candidates[1].token
            reloadBatch()
            panel.textKey("a")
            statusData.images.skipped.ollama = "0.41.2"
            reloadBatch()
            batchDialog.confirmed()
            check(!batchJob.running && batchView.failure === "imageChanged", "reject changed batch")
            batchView.back()
            statusData.services.strata.running = false
            reloadBatch()
            panel.textKey("a")
            check(!batchView.canBatch && !panel.updatingImage, "exclude stopped and skipped services")
            statusData.images.skipped = {}
            statusData.services.strata.running = true
            reloadBatch()
            click("updateAll (2)")
            batchDialog.confirmed()
            const sent = JSON.parse(batchJob.command[4])
            check(batchJob.command.slice(0,4).join(" ") === engine.cli + " images update-all --data"
                && batchJob.command[5] === "--apply" && sent.length === candidates.length
                && candidates.every((item, index) => Object.keys(sent[index]).length === Object.keys(item).length
                    && Object.keys(item).every(key => sent[index][key] === item[key])), "send only reviewed image targets")
            batchJob.stdout.read('{"service":"ollama","stage":"healthy"}')
            batchJob.stdout.read('{"service":"strata","stage":"pullImage"}')
            batchJob.stdout.read('{"service":"strata","stage":"unexpected"}')
            check(batchView.stages.ollama === "healthy" && batchView.stages.strata === "pullImage"
                && !batchView.canBatch, "independent progress")
            check(find(batchView, o => o.text && o.text.includes("Strata") && o.text.endsWith("pullImage")),
                "live stage shown on correct service")
            check(find(batchView, o => o.objectName === "track" && o.moving), "show activity for the batch")
            batchJob.finish("strata failed", 1)
            check(batchView.failure === "strata failed" && !engine.pending, "report partial failure")
            check(find(batchView, o => o.text && o.text.includes("Strata") && o.text.endsWith("failed")),
                "failed service no longer shows pull in progress")
            batchView.back()
            delete statusData.images.offers.ollama
            reloadBatch()
            click("updateAll (1)")
            batchDialog.confirmed()
            batchJob.stdout.read('{"service":"strata","stage":"running"}')
            batchJob.finish("")
            check(batchView.stage === "imagesUpdated" && !batchView.failure && engine.servicesPage, "batch finished")
            batchView.back()
            engine.selectPage("models")
            query("stack").finish({services: {}, models: [
                {id:"ollama/hot", runtime:"ollama", model:"hot", kind:"ollama", loaded:true, actions:["unload"]},
                {id:"ollama/cold", runtime:"ollama", model:"cold", kind:"ollama", loaded:false, actions:["load"]}
            ]})
            query("list").finish([])
            query("status").finish({models:{}})
            break
        case 12:
            const downloads = query("downloads")
            const adder = find(panel, o => "prompting" in o)
            const catalog = find(adder, o => o.objectName === "catalog")
            const installer = find(adder, o => o.objectName === "transfer")
            const prompt = find(adder, o => "confirmText" in o)
            const strataStack = model => ({services: {strata: {id: "d".repeat(12), running: true, health: "healthy"}},
                models: [{id: "strata/" + model, runtime: "strata", model: model, kind: "strata", loaded: false,
                    context: 131072, actions: ["load"]}]})
            const saved = ["now", "kept"].map(model => ({id: "strata/" + model, model: model, family: model, variant: "Q4",
                size: 1, contexts: [8192, 131072, 262144]}))
            const plan = {token: "one", model: "kept", cache: 1, need: 6, disk: 0, heuristic: false,
                free: {disk: 20, ram: 8, gpu: 10}, verdict: "memoryLow", alias: ""}
            const sentTo = process => JSON.parse(process.input || process.command[process.command.length - 1])
            if (downloads.running) downloads.finish([])
            engine.refresh()
            query("stack").finish(strataStack("now"))
            check(downloads.running && downloads.command.join(" ").includes("kiln catalog installed"), "look up downloads")
            downloads.finish(saved)
            check(panel.ids.join(" ") === "strata/now strata/kept", "list downloaded model once")
            query("stack").running = true
            query("stack").finish(strataStack("now"))
            check(!downloads.running, "no repeated lookup while the panel stays open")
            click("replace")
            check(panel.adding && catalog.running && !prompt.opened && sentTo(catalog).context === 131072
                && sentTo(catalog).name === "kept" && sentTo(catalog).variant === "Q4", "review with the current context")
            catalog.finish(plan)
            check(prompt.opened && prompt.selectedIndex === 0 && prompt.message.includes("kept · 128K")
                && prompt.message.includes("replaceWarning"), "ask before replacing")
            prompt.canceled()
            check(!installer.running && adder.page === "review", "cancel keeps the review")
            find(adder, o => o.objectName === "larger").clicked()
            check(!adder.review && sentTo(catalog).context === 262144, "review a larger context")
            catalog.finish(Object.assign({}, plan, {token: "two"}))
            check(!prompt.opened && !find(adder, o => o.objectName === "larger").enabled, "largest supported context")
            find(adder, o => o.clicked && o.visible && o.text === "replace").clicked()
            const reviewHeight = adder.implicitHeight
            check(prompt.confirmText === "replaceShort", "short confirmation label")
            prompt.confirmed()
            check(installer.running && sentTo(installer).token === "two" && sentTo(installer).context === 262144
                && !sentTo(installer).webui, "replace with the reviewed plan")
            const track = find(adder, o => o.objectName === "track")
            check(track.visible && track.moving && adder.implicitHeight < reviewHeight, "show activity without a percentage")
            widget.close()
            check(!track.moving, "no animation in a closed panel")
            widget.toggle()
            adder.progress = {stage: "pulling", completed: 4, total: 10}
            check(!track.moving && track.children[0].x === 0, "show the reported percentage")
            installer.finish("")
            adder.back()
            check(!panel.adding, "return to models")
            query("stack").finish(strataStack("kept"))
            downloads.finish(saved)
            check(panel.ids.join(" ") === "strata/kept strata/now", "previous model stays one step away")
            panel.selection = "strata/now"
            panel.activateRequested(0)
            catalog.finish(Object.assign({}, plan, {verdict: "diskLow"}))
            check(!prompt.opened, "no prompt without disk space")
            find(adder, o => o.objectName === "smaller").clicked()
            catalog.finish("gone", 1)
            check(adder.failure && !adder.review, "failed review cannot be applied")
            adder.back()
            check(!panel.adding, "leave a failed review")
            panel.textKey("+")
            check(!adder.direct && adder.contextSize === 8192, "search keeps its own context")
            catalog.finish(["strata"])
            adder.choose("kiln-llama", "ollama")
            check(adder.managed && adder.request().source === "hf", "search Hugging Face for a managed engine")
            adder.query("search")
            catalog.finish(["two/Tiny-GGUF"])
            adder.pick("two/Tiny-GGUF")
            catalog.finish(["Q4/tiny.gguf"])
            adder.pick("Q4/tiny.gguf")
            catalog.finish(Object.assign({}, plan, {model: "tiny", reused: 2, fit: "split", parts: ["projector"], similar: {name: "near", rate: 21.5}}))
            check(!!find(adder, o => o.text && String(o.text).includes("part.projector") && String(o.text).includes("studio.fit.split")
                && String(o.text).includes("reused")), "show files, placement and reuse")
            adder.confirming = true
            check(prompt.message.includes("managedWarning") && prompt.selectedIndex === 0, "confirm a managed download")
            prompt.canceled()
            adder.reset()
            adder.back()
            engine.refresh()
            query("stack").finish(strataStack("now"))
            downloads.finish("offline", 1)
            check(engine.problem.includes("Kiln") && panel.ids.length === 1, "report a failed lookup")
            engine.refresh()
            query("stack").finish({services: {}, models: [
                {id:"ollama/hot", runtime:"ollama", model:"hot", kind:"ollama", loaded:true, actions:["unload"]},
                {id:"ollama/cold", runtime:"ollama", model:"cold", kind:"ollama", loaded:false, actions:["load"]}
            ]})
            check(!downloads.running, "no lookup without Strata")
            for (const kind of ["list", "status"])
                if (query(kind).running) query(kind).finish(kind === "list" ? [] : {models:{}})
            break
        case 13:
            const preference = find(engine, o => String(o.path).endsWith("/kiln/harness"))
            preference.contents = "invalid"
            check(engine.harness === "opencode", "unknown preference falls back to OpenCode")
            click("settings  ,")
            check(panel.settingsOpen && panel.blocked, "gear opens Settings")
            const options = find(panel, o => "choice" in o && "toggle" in o)
            options.moveRequested(0, 1)
            check(options.choice === "pi", "arrow keys change the harness")
            options.tabRequested(1)
            check(options.choice === "opencode", "Tab changes the harness")
            options.closeRequested()
            check(!panel.settingsOpen && preference.contents === "invalid", "Escape leaves Settings unchanged")
            click("settings  ,")
            options.tabRequested(1)
            options.activateRequested(0)
            check(!panel.settingsOpen && preference.contents === "pi\n", "Enter saves the harness")
            preference.contents = "opencode"
            click("settings  ,")
            click("pi")
            check(!panel.settingsOpen && preference.contents === "pi\n", "save Pi")
            const hot = find(panel, b => b.clicked && b.tooltipText === "launch pi" && b.selected)
            const cold = find(panel, b => b.clicked && b.tooltipText === "launch pi" && !b.selected)
            check(hot && cold && hot.visible && cold.visible, "Run on each row")
            Util.launch = null
            cold.clicked()
            check(panel.current.id === "ollama/cold" && engine.pending === "load" && !hot.enabled,
                "Run loads the clicked row and locks other actions")
            job.finish("out of memory", 1)
            check(!Util.launch && widget.opened && engine.problem.includes("out of memory"), "failed load stays open")
            cold.clicked()
            widget.close()
            widget.toggle()
            job.finish("")
            check(!Util.launch && widget.opened, "close cancels launch even after reopening")
            hot.clicked()
            check(!job.running && !widget.opened && Util.launch.slice(-2).join(" ") === "pi ollama/hot",
                "resident model opens immediately with the saved harness")
            widget.toggle()
            panel.textKey("l")
            check(panel.studioOpen && panel.blocked, "launcher in panel")
            break
        case 14: {
            const studio = find(panel, o => "modelId" in o && "tuning" in o)
            const studioJob = find(studio, o => "generation" in o)
            const pack = "Qwen4-35B-A3B-NVFP4"
            const data = {gpu:{name:"RTX 4080",id:"gpu",total:16000,free:4000,engines:["basalt-rtx40","basalt-ada"]},
                packs:[{name:pack,size:34384266513,installed:false,context:1048576,speculative:true,downloadable:true}],installed:[],history:[]}
            const local = {runtime:"local",id:"local/demo",kind:"strata",model:"demo",loaded:true,console:9000,context:8192}
            function finish(value, code = 0) {
                studioJob.stdout.read(JSON.stringify(value))
                studioJob.finish("", code)
            }
            function choose(key) {
                const index = studio.page ? studio.choices.findIndex(o => o.id === key) : studio.actions.indexOf(key)
                check(index >= 0, "missing launcher choice " + key + " in " + studio.page)
                studio.activate(index)
            }
            function review(key, accept = false) {
                choose(key)
                check(studioJob.running && studioJob.mode === "preview", "preview " + key)
                finish({token:"preview",download:42,build:"test/archive"})
                check(studio.summary().length && studio.choices[0].id === "cancel", "review target and cancel first")
                choose(accept ? "apply" : "cancel")
            }
            query("stack").finish({services:{},models:[local]})
            finish(data)
            check(studio.row.console === 9000 && studio.client === "pi", "explicit client and console port")
            studio.moveRequested(0,1)
            studio.tabRequested(-1)
            studio.activateRequested(0)
            check(studio.page === "model" && studio.automatic, "model first across engines")
            choose("qwen4-35b-a3b")
            check(studio.detail("engine").includes("studio.auto"), "visible selection mode")
            check(studio.modelId === pack && studio.engine === "basalt-rtx40", "automatic compatible build")
            const pins = find(studio, o => String(o.path).endsWith("/kiln/engine-pins.json"))
            choose("engine")
            choose("@pin")
            check(studio.problem.length > 0, "protect invalid preference file")
            pins.contents = ""
            choose("engine")
            choose("+basalt-ada")
            check(!studio.automatic && studio.modelId === pack, "manual selection keeps the model")
            choose("engine")
            choose("@pin")
            check(studio.automatic && studio.current.pinned && studio.engine === "basalt-ada", "pin exact variant")
            choose("engine")
            choose("+basalt-rtx40")
            choose("engine")
            choose("@auto")
            check(studio.engine === "basalt-ada", "restore pin")
            choose("engine")
            choose("@pin")
            check(!studio.current.pinned && studio.engine === "basalt-rtx40", "remove pin and resolve again")
            check(studio.recent.length === 0 && !studio.favorites.length, "no history yet")
            studio.used()
            check(studio.recent[0] === "qwen4-35b-a3b", "recent model")
            studio.textKey("f")
            check(studio.favorites[0] === "qwen4-35b-a3b" && studio.listed[0].family === "qwen4-35b-a3b", "favorite first")
            choose("model")
            check(studio.choices[0].detail.startsWith("★"), "mark a favorite")
            studio.textKey("f")
            check(!studio.favorites.length && studio.choices[0].detail.startsWith("studio.recent"), "remove a favorite with the keyboard")
            studio.closeRequested()
            choose("engine")
            check(!!find(studio, o => o.text && String(o.text).includes("studio.because.")), "explain the automatic engine")
            choose("@favorite")
            check(studio.favorites.length === 1 && !studio.current.pinned, "favorites and pins stay separate")
            const previous = engine.stack
            const direct = Object.assign({}, previous.models[0], {runtime:"strata",id:"strata/qwen4-35b-a3b-compact",name:"Qwen4 Compact"})
            engine.stack = Object.assign({}, previous, {models:[direct]})
            engine.downloads = [{id:"strata/next",name:"Next",contexts:[8192],family:"next",variant:"Q4",size:5}]
            choose("model")
            choose("next")
            check(studio.primary === "replace" && !studio.actions.includes("benchmark"), "review downloaded Strata model")
            choose("model")
            choose("qwen4-35b-a3b")
            check(studio.modelId === direct.id, "prefer installed model over download")
            studio.snapshot = Object.assign({},data,{packs:[Object.assign({},data.packs[0],{installed:true})],
                installed:["basalt-ada"],history:[{id:"kiln-basalt/" + pack,settings:{engine:"basalt-ada"},gpu_id:"gpu",rate:99}]})
            choose("model")
            choose("qwen4-35b-a3b")
            check(studio.engine === "basalt-ada" && studio.detail("engine").includes("99.0"), "choose measured managed build")
            engine.stack = previous
            engine.downloads = []
            studio.snapshot = data
            choose("engine")
            choose("+basalt-rtx40")
            data.packs.push({name:"local-pack",size:21,installed:true,downloadable:false,context:262144,speculative:false})
            data.profiles = {["gpu/basalt-rtx40/" + pack]:{profile:"custom",cuda:true,context:65536,kv:"int8",spec:8,reserve:1024,ram:8192,port:18091}}
            studio.snapshot = Object.assign({},data)
            choose("model")
            choose("local-pack")
            check(studio.routeTitle("install") === "studio.engineOnly" && !studio.speculative, "local pack needs only an engine")
            choose("model")
            choose(pack)
            check(!("cuda" in studio.tuning) && studio.tuning.spec === 8, "restore old window without the removed verifier")
            const chip = find(studio, o => o.clicked && o.modelData === "speed")
            chip.clicked()
            check(studio.tuning.profile === "speed" && chip.selected && !studio.page, "one-click profile")
            choose("tune")
            for (const setting of ["speed","quality","long"]) choose(setting)
            check(studio.tuning.profile === "long" && studio.tuning.context === 1048576, "Qwen4 long preset")
            for (let i = 0; i < 4; i++) choose("kv")
            check(studio.tuning.kv === "q4_0-stream" && studio.describe(studio.tuning).includes("studio.stream"), "streamed long context")
            choose("context")
            check(studio.tuning.kv === "q4_0", "small context drops streaming")
            for (const setting of ["kv","ram","reserve","port"]) choose(setting)
            check(studio.tuning.profile === "custom" && studio.tuning.context === 8192, "wrap custom context")
            choose("auto")
            check(studioJob.mode === "tune" && studioJob.request.context === 8192, "tune for the chosen context")
            finish({measured:true,settings:{context:8192,kv:"q4_0",reserve:1024,ram:8192,port:18091,spec:8}})
            check(studio.tuning.profile === "auto" && studio.tuning.spec === 8 && studio.note === "studio.tuned.measured", "measured settings")
            studio.tuning = Object.assign({}, studio.tuning, {spec:null})
            studio.closeRequested()
            review("install",true)
            studioJob.stdout.read('{"stage":"download","completed":0,"total":10}')
            check(engine.pending === "studio" && studio.note.includes("10"), "progress")
            finish({stage:"done"})
            data.installed = ["basalt-rtx40"]
            data.packs[0].installed = true
            finish(data)
            choose("install")
            finish({token:"test",download:34384266513,build:"test/archive",replace:true})
            check(studio.summary().includes("studio.damaged"), "warn before replacing a damaged pack")
            studio.back()
            choose("tune")
            choose("spec")
            check(studio.tuning.spec === 0, "explicit speculation off")
            choose("spec")
            choose("spec")
            check(!studio.choices.some(item => item.id === "cuda"), "stock engine only")
            studio.closeRequested()
            review("start",true)
            check(studioJob.request.spec === 4 && !("cuda" in studioJob.request), "start with reviewed window")
            finish({stage:"done"})
            finish(Object.assign({},data,{active:{engine:"basalt-rtx40",model:pack}}))
            check(studio.source === "kiln-basalt" && !studio.canRun && studio.modelId.endsWith(pack), "retain managed target during startup")
            const live = {engine:"basalt-rtx40",model:"local-pack"}
            studio.snapshot = Object.assign({},data,{active:live})
            studio.selectEngine("+basalt-rtx40",pack)
            check(studio.primary === "switch" && studio.canRun, "switch without stopping first")
            choose("switch")
            finish({token:"token",loaded:["ollama/big"],links:["webui"]})
            check(studio.summary().includes("local-pack") && studio.summary().includes("studio.relinks"), "show both engines and linked apps")
            check(studio.choices[0].id === "cancel" && studio.choices[2].detail === "ollama/big", "offer to unload other models")
            choose("unload")
            check(studioJob.request.unload && studioJob.request.token === "token" && !("loaded" in studioJob.request), "unload and switch")
            finish({stage:"done"})
            finish(Object.assign({},data,{active:{engine:"basalt-rtx40",model:pack}}))
            check(studio.source === "kiln-basalt" && studio.modelId.endsWith(pack), "follow the new engine")
            review("stop",true)
            finish({stage:"done"})
            finish(data)
            check(studio.managed && studio.ready, "tuning restored on stop")
            data.memory = {system:{total:64000,available:32000},engines:[{name:"strata",used:25600,limit:25600}],
                warnings:[{code:"capped",engine:"strata",limit:25600}]}
            studio.snapshot = Object.assign({},data)
            check(studio.warning === "studio.warn.capped", "explain the engine limit")
            studio.snapshot = Object.assign({},data,{memory:{warnings:[{code:"future"}]}})
            check(studio.warning === "", "ignore unknown warnings")
            studio.snapshot = Object.assign({},data,{packs:data.packs.map(p => Object.assign({fit:"split"},p))})
            choose("model")
            choose("local-pack")
            check(studio.detail("model").includes("studio.fit.split"), "memory fit")
            check(studio.primary === "start" && !studio.actions.includes("install"), "no replacement download for a local file")
            choose("gateway")
            check(studio.choices.length === 1 && studio.lastChoice() === "studio.gateway.hint", "gateway off")
            choose("on")
            check(studioJob.request.action === "gateway" && studioJob.request.port === 18100 && !studioJob.request.switch, "review the local API")
            finish({token:"token"})
            check(studio.summary().includes("18100") && studio.choices[0].id === "cancel", "API review")
            studio.back()
            studio.snapshot = Object.assign({},studio.snapshot,{gateway:{enabled:true,port:18100,switch:false,last:{model:"ollama/a",task:"code",reason:"fastest"}}})
            choose("gateway")
            check(studio.lastChoice().includes("studio.gateway.last"), "explain the last choice")
            choose("address")
            choose("key")
            check(studio.note === "studio.copied", "copy access details")
            choose("switch")
            check(studioJob.request.switch === true, "ask before automatic switching")
            finish({token:"token"})
            studio.back()
            choose("gateway")
            studio.snapshot = Object.assign({},studio.snapshot,{abilities:[{name:"listen",installed:false,size:1073741824},
                {name:"search",installed:true,size:2147483648},{name:"future",installed:true,size:1}]})
            check(studio.choices.map(c => c.id).join() === "address,key,switch,listen,search,knowledge,off", "list known abilities")
            check(studio.choices[3].detail === "1.00 GiB" && studio.choices[4].detail === "studio.on", "ability state")
            choose("listen")
            check(studioJob.request.action === "enable" && studioJob.request.engine === "listen", "review an ability")
            finish({token:"token",download:1073741824})
            check(studio.summary().includes("studio.ability.listen") && studio.summary().includes("1.00 GiB"), "show the download")
            studio.back()
            choose("gateway")
            choose("search")
            check(studioJob.request.action === "disable", "review deleting an ability")
            finish({token:"token",size:2147483648})
            check(studio.choices[0].id === "cancel" && studio.summary().includes("2.00 GiB"), "show freed space")
            studio.back()
            choose("gateway")
            studio.snapshot = Object.assign({},studio.snapshot,{knowledge:{folders:[{path:"/home/me/Docs",files:3,unread:1}],memories:["I grow: basil"]}})
            check(studio.choices.find(c => c.id === "knowledge").detail === "2", "count documents and memories")
            choose("knowledge")
            check(studio.choices.map(c => c.title).join() === "/home/me/Docs,I grow: basil", "list documents and memories")
            check(studio.choices[0].detail === "studio.files · studio.unread", "report files that could not be read")
            check(!!find(studio, o => o.text === "studio.knowledge.hint"), "explain who reads them")
            choose("forget:I grow: basil")
            check(studioJob.request.action === "forget" && studioJob.request.text === "I grow: basil", "review forgetting")
            finish({token:"token"})
            check(studio.summary() === "I grow: basil" && studio.choices[0].id === "cancel", "show what is forgotten")
            studio.back()
            check(studio.page === "knowledge", "return to the list")
            const entry = find(studio, o => o.maximumLength === 500)
            studio.add("")
            check(!studioJob.running, "ignore an empty line")
            entry.text = " ~/Notes "
            entry.accepted()
            check(studioJob.request.action === "index" && studioJob.request.text === "~/Notes", "review a folder")
            finish({token:"token",path:"/home/me/Notes",files:12})
            check(studio.summary() === "/home/me/Notes\nstudio.files", "show the folder")
            choose("apply")
            studioJob.stdout.read('{"stage":"index","completed":3,"total":12}')
            check(studio.note === "studio.stage.index  3 / 12", "indexing progress")
            const before = studio.snapshot
            finish({stage:"done"})
            check(studio.page === "knowledge" && !entry.text, "clear the added folder")
            finish(before)
            if (studioJob.running) finish({})
            check(entry.enabled, "accept another line")
            entry.text = "I live by the sea"
            entry.accepted()
            check(studioJob.request.action === "remember" && studioJob.input.includes(studioJob.request.text)
                && !studioJob.command.join(" ").includes(studioJob.request.text), "review a memory off the command line")
            finish({token:"token"})
            studio.back()
            studio.back()
            check(studio.page === "gateway", "leave the list")
            choose("off")
            finish({token:"token"})
            check(studio.summary() === "kiln/auto", "review turning the API off")
            studio.back()
            choose("delete")
            finish({token:"token",size:1073741824})
            check(studio.summary().includes("1.00 GiB") && studio.choices[0].id === "cancel", "review a deletion")
            check(!!find(studio, o => o.text === "studio.review.deleteLocal"), "warn that a local file cannot come back")
            studio.back()
            choose("model")
            choose(pack)
            review("optimize", true)
            finish({stage:"done"})
            data.history = [{id:"local/demo",settings:studio.tuning,rate:24,ttft:0.23,input:240,tokens:128}]
            finish(data)
            check(studio.page === "history" && studio.choices[0].detail === "24.0 tok/s", "measured history")
            studio.snapshot = Object.assign({},data,{history:[{id:"kiln-basalt/" + pack,settings:{engine:"basalt-rtx40"},rate:24,ttft:0.2,prompt_rate:1000,input:240,tokens:128}]})
            studio.closeRequested()
            studio.selectEngine("+basalt-rtx40",pack)
            choose("start")
            finish({token:"token"})
            check(studio.summary().includes("studio.firstToken"), "estimate the first token")
            choose("apply")
            studioJob.stdout.read('{"stage":"load","completed":5368709120,"total":10737418240}')
            check(studio.note.includes("studio.stage.load") && studio.note.includes("50%") && studio.loaded === 0.5, "loading progress")
            studioJob.stdout.read('{"stage":"measure","completed":1,"total":3}')
            check(studio.note.endsWith("1 / 3"), "count short steps")
            finish({stage:"done"})
            finish(data)
            check(studio.loaded === 0, "progress ends with the job")
            if (studioJob.running) finish({measured:false})
            studio.go("history")
            break
        }
        case 15: {
            const view = find(panel, o => "tuning" in o && "modelId" in o)
            const proc = find(view, o => "generation" in o)
            const done = (value, code = 0) => {
                proc.stdout.read(JSON.stringify(value))
                proc.finish("", code)
            }
            view.back()
            view.selectEngine("local","local/demo")
            const select = key => {
                if (view.page) view.activate(view.choices.findIndex(o => o.id === key))
                else view.activate(view.actions.indexOf(key))
            }
            view.snapshot = {gguf:[{name:"New-GGUF",installed:true,mtp:3}],gpu:{engines:[]},installed:["llama.cpp"]}
            select("engine")
            select("+llama.cpp")
            check(view.modelId === "New-GGUF" && view.primary === "start" && !view.actions.includes("optimize"), "GGUF engine selection")
            select("tune")
            check(view.choices.length === 4 && view.tuning.spec === 3, "GGUF tuning only")
            select("auto")
            done({measured:false,settings:{context:16384,port:18091,spec:3}})
            check(view.tuning.profile === "auto" && view.tuning.context === 16384 && !("kv" in view.tuning), "GGUF settings from hardware")
            view.snapshot = Object.assign({}, view.snapshot)
            view.textKey("r")
            done(Object.assign({}, view.snapshot))
            check(proc.mode === "tune", "tune a model without saved settings")
            done({measured:false,settings:{context:32768,port:18091,spec:3}})
            select("spec")
            select("context")
            check(view.tuning.spec === 0 && view.tuning.context === 65536, "MTP off")
            view.back()
            select("start")
            done({token:"test"})
            check(view.summary().includes("New-GGUF") && !view.summary().includes("undefined"), "GGUF review")
            select("apply")
            done({stage:"done"})
            done({active:{engine:"llama.cpp",model:"New-GGUF"}})
            check(view.source === "kiln-llama" && view.modelId === "kiln-llama/New-GGUF", "GGUF target retained")
            const plain = view.snapshot, target = view.modelId, app = view.client
            view.snapshot = Object.assign({}, plain, {abilities:[{name:"route",installed:false,size:7516192768}]})
            view.client = "odysseus"
            check(!view.actions.includes("route"), "no tool router for other models")
            view.modelId = "kiln-llama/Ajax-9B"
            check(view.routeTitle("route") === "studio.ability.route" && view.detail("route") === "7.00 GiB", "offer the tool router")
            select("route")
            check(proc.request.action === "enable" && proc.request.engine === "route", "review the tool router")
            done({token:"test",download:7516192768})
            check(view.summary().includes("studio.about.route"), "explain the tool router")
            check(!!find(view, o => o.text === "studio.review.route"), "say what the router downloads")
            view.back()
            view.snapshot = Object.assign({}, plain, {abilities:[{name:"route",installed:true,size:7516192768}]})
            check(view.detail("route") === "studio.on", "tool router state")
            select("route")
            check(proc.request.action === "disable", "review removing the tool router")
            done({token:"test",size:7516192768})
            view.back()
            view.client = "webui"
            check(!view.actions.includes("route"), "tool router needs Odysseus")
            view.client = app
            view.modelId = target
            view.snapshot = plain
            view.snapshot = {}
            view.selectEngine("local","local/demo")
            for (const choice of ["console","custom","librechat","lobehub","webui","odysseus","anythingllm"]) {
                select("frontend")
                select(choice)
                select(view.primary)
                if (choice === "console") {
                    check(Util.launch[1] === "http://127.0.0.1:9000", "console stays local")
                    continue
                }
                done({token:"test"})
                check(view.summary().length > 0, "frontend review")
                view.back()
            }
            view.snapshot = {frontends:{anythingllm:{model:"local/demo",port:8081,pending:true}}}
            check(!view.canRun && view.actions.includes("disconnect"), "incomplete setup only offers cleanup")
            view.snapshot = {frontends:{anythingllm:{model:"local/demo",port:8081}},active:{engine:"basalt",model:"pack"}}
            select("open")
            check(Util.launch[1].endsWith(":8081"), "linked frontend")
            for (const action of ["disconnect","stop","benchmark"]) {
                select(action)
                done({token:"test"})
                check(view.summary().length > 0, "confirm " + action)
                view.back()
            }
            view.textKey("r")
            proc.stdout.read("bad")
            proc.finish("",1)
            check(view.problem.length, "status failure")
            select("benchmark")
            done({token:"test"})
            select("apply")
            done({},1)
            check(view.problem.length && proc.mode === "status", "recheck after failure")
            done({})
            select("benchmark")
            view.back()
            done({token:"stale"})
            check(!view.reviewed && !panel.studioOpen, "stale preview discarded")
            panel.openStudio()
            done({})
            view.go("frontend")
            select("opencode")
            select("open")
            check(Util.launch.slice(-2).join(" ") === "opencode local/demo" && !widget.opened, "one-shot client")
            console.log("KILN_PASS")
            Qt.quit()
        }
        }
    }
}
