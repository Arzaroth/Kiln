import {readFileSync} from "node:fs"
import vm from "node:vm"

const models = {}
vm.runInNewContext(readFileSync("Models.js", "utf8"), models)
const payload = JSON.stringify(Array.from({length: 200}, (_, i) =>
    ({id: "alpha-" + i, kind: "text", available: true, memory_gib: 8, memory_kind: "ram"})))
for (let i = 0; i < 100; i++) {
    const recipes = models.parse("list", payload)
    const rows = models.inventory(recipes, {models: {}}, null, {}, 16, "", false)
    if (rows.length !== 200) throw Error("Incomplete catalog")
}
