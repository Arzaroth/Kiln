import json
from strata_cli.launch.catalog import Catalog
c = Catalog(root="/data/install")
print(json.dumps([dict(family=r.family, title=r.family_title, variant=r.model,
    model=c.model_name_of(r.family, r.model), size=r.download_gb,
    installed=r.installed, disk=0 if r.installed else r.disk_need_gb or r.download_gb,
    weights=r.memory_gb or r.fit_gb, kv=c.kv_gb(1024, family=r.family)*1e9/1024,
    contexts=c.contexts_for(r.family, r.model))
    for r in c.rows() if r.offered and not r.custom]))
