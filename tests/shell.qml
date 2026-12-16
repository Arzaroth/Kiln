import QtQuick
import QtTest as Test
import Quickshell
import qs.Commons
import "plugin"

ShellRoot {
    Engine { id: engine }
    Translations { id: strings; directory: Qt.resolvedUrl("plugin/i18n") }
    Window {
        visible: true
        width: 440
        height: 640
        Manager {
            id: panel
            anchors.fill: parent
            backend: engine
            labels: strings
            Test.TestEvent { id: keys }
        }
    }

    Timer {
        interval: 50
        repeat: true
        running: true
        property int stage: 0

        function check(condition, message) {
            if (condition) return
            console.log("MANAGER_FAIL", stage, message)
            Qt.quit()
            throw new Error(message)
        }

        onTriggered: {
            if (engine.loading || engine.pending || engine.imageChecking) return
            const add = panel.children.find(child => "engines" in child)
            const images = panel.children.find(child => "versions" in child)
            const setup = panel.children.find(child => "catalog" in child)
            if ((stage !== 10 && add.busy) || setup.busy) return
            switch (stage) {
            case 0:
                check(engine.version === Quickshell.env("EXPECTED_VERSION"), "manifest version")
                check(engine.rows.length === 0, "an unopened panel ran a query")
                engine.opened = true
                break
            case 1:
                if (!engine.memory.alpha) return
                check(engine.rows.length === 2 && engine.rows[0].pinned, "catalog or default")
                check(panel.current.id === "alpha" && panel.current.memory === 12.3, "selection or memory")
                check(engine.harness === "opencode", "default harness")
                panel.forceActiveFocus()
                keys.keyClick(Qt.Key_Comma, 0, 0)
                check(panel.settingsOpen, "settings shortcut")
                keys.keyClick(Qt.Key_Right, 0, 0)
                keys.keyClick(Qt.Key_Escape, 0, 0)
                check(!panel.settingsOpen && panel.activeFocus && engine.harness === "opencode", "cancel choice")
                keys.keyClick(Qt.Key_Comma, 0, 0)
                keys.keyClick(Qt.Key_Tab, 0, 0)
                keys.keyClick(Qt.Key_Return, 0, 0)
                check(!panel.settingsOpen && panel.activeFocus && engine.harness === "pi", "save choice")
                panel.moveRequested(0, 1)
                check(panel.current.id === "beta" && panel.actions[0] === "setup", "keyboard selection")
                panel.activateRequested(0)
                check(engine.confirmation.action === "setup", "setup confirmation")
                engine.opened = false
                check(!engine.confirmation, "close cancels")
                engine.opened = true
                engine.sharing = true
                break
            case 2:
                engine.request("box/alpha", "pair")
                check(engine.confirmation.row.dns === "box.example", "pair confirmation")
                const next = JSON.parse(JSON.stringify(engine.network))
                next.models["box/alpha"].dns = "changed.example"
                engine.network = next
                engine.confirm()
                check(!engine.pending, "changed peer")
                engine.sharing = false
                engine.request("alpha", "remove")
                check(!engine.pending && engine.confirmation.action === "remove", "remove confirmation")
                engine.status = {models: {}}
                engine.confirm()
                check(!engine.pending, "missing target")
                engine.refresh()
                break
            case 3:
                engine.request("alpha", "remove")
                panel.selection = "beta"
                engine.confirm()
                check(engine.pending === "remove" && engine.target === "alpha", "selection changed target")
                engine.request("beta", "setup")
                check(!engine.confirmation, "second command while busy")
                break
            case 4:
                check(engine.failure.includes("mock refusal"), "action failure")
                check(panel.current.id === "strata/test-q" && panel.actions[0] === "launch", "runtime model")
                panel.tabRequested(1)
                check(engine.servicesPage && panel.current.service === "strata", "service page")
                panel.activateRequested(0)
                check(engine.confirmation.action === "stopService" && !engine.pending, "service confirmation")
                engine.opened = false
                check(!engine.confirmation && engine.modelsPage, "reset on close")
                engine.opened = true
                panel.openCatalog()
                break
            case 5:
                check(add.runtime === "ollama", "runtime choice")
                add.query("search")
                break
            case 6:
                check(add.results[0] === "demo", "catalog result")
                add.pick(add.results[0])
                break
            case 7:
                check(add.results[0] === "4b", "variant")
                add.pick(add.results[0])
                break
            case 8:
                check(add.review.model === "demo:4b", "model preview")
                add.confirming = true
                break
            case 9:
                add.apply()
                break
            case 10:
                if (!add.progress) return
                check(add.fraction === 0.5, "streamed download progress")
                add.cancel()
                break
            case 11:
                check(add.page === "failed" && add.failure, "canceled process")
                add.leave()
                panel.openServices()
                break
            case 12:
                check(setup.row.id === "ollama" && setup.allowed, "service catalog")
                setup.nvidia = true
                setup.review()
                break
            case 13:
                check(!!setup.confirmation, "service review")
                setup.apply()
                break
            case 14:
                check(setup.finished && !setup.failure && setup.progress.stage === "healthy", "service activation")
                setup.leave()
                engine.selectPage("services")
                panel.textKey("i", 0)
                break
            case 15:
                check(panel.current.latest === "0.2.31-cuda13", "Strata image variant")
                panel.textKey("a", 0)
                check(images.visible && !!images.confirmation && images.batch.length === 1, "review all images")
                keys.keyClick(Qt.Key_Return, 0, 0)
                check(!panel.updatingImage && !engine.pending && panel.activeFocus, "cancel batch with Enter")
                panel.moveRequested(-1, 0)
                panel.activateRequested(0)
                break
            case 16:
                check(images.visible && images.canUpdate, "image update entry point")
                check(images.activeFocus && keys.keyClick(Qt.Key_Return, 0, 0), "keyboard focus")
                break
            case 17:
                check(!!images.confirmation, "image update confirmation")
                keys.keyClick(Qt.Key_Return, 0, 0)
                check(!images.confirmation && !engine.pending && images.activeFocus, "Enter cancels and returns focus")
                keys.keyClick(Qt.Key_Return, 0, 0)
                check(!!images.confirmation, "reopen with Enter")
                keys.keyClick(Qt.Key_Right, 0, 0)
                check(images.children.find(c => "selectedIndex" in c).selectedIndex === 1, "move to Confirm")
                keys.keyClick(Qt.Key_Return, 0, 0)
                check(engine.pending === "image", "explicitly confirm image update")
                break
            case 18:
                check(images.stage === "healthy" && !images.failure, "image job completed")
                check(images.row.identity === "bbccddeeff00" && images.row.image.endsWith(":0.2.31-cuda13")
                    && images.rollback.tag === "0.2.27-cuda13", "replacement and recovery refreshed")
                console.log("MANAGER_PASS")
                Qt.quit()
            }
            stage++
        }
    }
}
