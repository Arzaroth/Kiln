#!/usr/bin/env bash
set -euo pipefail

current=arzaroth.kiln
legacy=arzaroth.local-models
plugins=${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins
previous=""
unset previous_bar edited_bar
installed=false
migrating=false
saved=false
published=false
bar_change_pending=false
marker=$HOME/.local/share/kiln/.kiln-install
self=${BASH_SOURCE[0]:-}
source_dir=""
if [[ -n $self ]]; then
    source_dir=$(cd "$(dirname "$self")/.." && pwd)
fi

fail() { echo "$*" >&2; exit 1; }

download() {
    local tag=$1
    local url=${KILN_DOWNLOAD_URL:-https://github.com/Arzaroth/Kiln/releases/download}
    if [[ -z $tag ]]; then
        tag=$(curl -fsSL "${KILN_API_URL:-https://api.github.com/repos/Arzaroth/Kiln}/releases/latest" | jq -er .tag_name)
    fi
    [[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Invalid release tag"
    local name
    name=kiln-$tag-linux-$(uname -m)
    curl -fsSL "$url/$tag/$name.tar.gz" -o "$work/$name.tar.gz"
    curl -fsSL "$url/$tag/SHA256SUMS" -o "$work/SHA256SUMS"
    (cd "$work" && sha256sum "$name.tar.gz" | grep -Fxqf - SHA256SUMS) || fail "Release checksum mismatch"
    tar -xzf "$work/$name.tar.gz" -C "$work"
    source_dir=$work/$name
    [[ $(jq -er .version "$source_dir/manifest.json") == "${tag#v}" ]] || fail "Version mismatch"
}

other_widget_absent() {
    local other=$plugins/$legacy
    if [[ $1 == "$other" ]]; then other=$plugins/$current; fi
    [[ ! -e $other && ! -L $other ]]
}

widget_paths_absent() {
    [[ ! -e $plugins/$current && ! -L $plugins/$current &&
        ! -e $plugins/$legacy && ! -L $plugins/$legacy ]]
}

installer_owned() {
    local path=$1
    [[ ! -L $path && ! -e $path/.git && ! -L $path/.git && -f $path/.kiln-install && ! -L $path/.kiln-install ]]
}

original_widget_at() {
    installer_owned "$1" && [[ $1 -ef /proc/self/fd/$widget_fd ]]
}

original_paths_restored() {
    if [[ -z $previous ]]; then
        widget_paths_absent
    else
        original_widget_at "$previous" && other_widget_absent "$previous"
    fi
}

published_widget_at() {
    local path=$1
    installer_owned "$path" && [[ $path -ef /proc/self/fd/$staged_fd &&
        $path/.kiln-install -ef $work/widget-marker ]]
}

restore_file() {
    if [[ -e $1 || -L $1 ]]; then
        mv -Tf "$1" "$2"
    else
        rm -f "$2"
    fi
}

restore_directory() {
    widget_paths_absent && mv -Tn "$1" "$2" && [[ ! -e $1 && ! -L $1 ]]
}

cleanup() {
    local status=$? keep=false displaced=false before_rescan
    if [[ $status != 0 && $installed == true ]]; then
        if [[ $migrating == false ]]; then
            restore_file "$work/marker" "$marker" || keep=true
            restore_file "$work/bin" "$HOME/.local/bin/kiln" || keep=true
        fi
        if [[ $published == true ]] && published_widget_at "$target"; then
            if ! mv -T "$target" "$work/failed"; then
                echo "Could not move the failed widget from $target" >&2
                keep=true
            elif ! published_widget_at "$work/failed" && ! restore_directory "$work/failed" "$target"; then
                echo "Replaced plugin kept in $work/failed" >&2
                displaced=true
                keep=true
            fi
        fi
    fi
    if [[ $saved == true ]] && ! original_widget_at "$work/old"; then
        echo "Saved plugin changed during installation" >&2
        keep=true
    elif [[ $status != 0 && ( -e $work/old || -L $work/old ) ]]; then
        if [[ $displaced == true ]] || ! restore_directory "$work/old" "$previous"; then
            keep=true
        fi
    fi
    if [[ $status != 0 && ( $installed == true || $saved == true ) ]]; then
        if [[ $bar_change_pending == false && -n $previous_id ]] && before_rescan=$(bar_widget verify) &&
            [[ $before_rescan == "$previous_bar" || $before_rescan == "${edited_bar:-}" ]]; then
            bar_change_pending=true
        fi
        if ! original_paths_restored; then
            echo "Plugin paths changed during rollback. Check $plugins/$current and $plugins/$legacy before rescanning." >&2
            echo "Backup kept in $work" >&2
            return
        fi
        omarchy-shell shell rescanPlugins >/dev/null || true
        if [[ -f $work/bar.json ]] && ! restore_bar; then
            echo "Could not restore the Kiln bar entry. Check the Omarchy layout against $work/bar.json." >&2
            keep=true
        fi
    fi
    if [[ ( $status != 0 || $saved != true ) && ( -e $work/old || -L $work/old ) ]]; then
        keep=true
    fi
    if [[ -e $work/failed || -L $work/failed ]] && { [[ $published != true ]] || ! published_widget_at "$work/failed"; }; then
        keep=true
    fi
    if [[ $keep == true ]]; then
        echo "Backup kept in $work" >&2
    else
        rm -rf "$work"
    fi
}

check_widget_owner() {
    installer_owned "$1" || fail "Existing plugin is managed separately: $1"
}

find_widget() {
    local path
    for path in "$plugins/$current" "$plugins/$legacy"; do
        [[ -e $path || -L $path ]] || continue
        [[ -z $previous ]] || fail "Both Kiln plugin directories exist. Keep only one before installing."
        [[ -d $path && ! -L $path ]] || fail "Existing plugin is managed separately: $path"
        exec {widget_fd}<"$path/"
        check_widget_owner "$path"
        previous=$path
    done
}

save_widget() {
    if [[ -n $previous ]]; then
        if [[ $previous == "$plugins/$previous_id" ]]; then
            restorable_options || fail "Cannot safely restore the current Kiln bar settings"
        fi
        mv -T "$previous" "$work/old"
        [[ $work/old -ef /proc/self/fd/$widget_fd ]] || fail "Plugin directory changed during installation"
        check_widget_owner "$work/old"
        saved=true
    fi
}

bar_widget() {
    local state digest
    state=$(omarchy-shell shell listShellConfig | jq -ceS --arg current "$current" --arg legacy "$legacy" '
        .bar.layout
        | if type != "object" or any(.[]; type != "array") then error("Invalid Omarchy bar layout") else . end
        | [to_entries[] as $section | $section.value | to_entries[]
          | (.value | if type == "object" then .id else . end) as $id
          | if ($id | type) != "string" or $id == "" then error("Invalid Omarchy bar layout") else . end
          | select($id == $current or $id == $legacy)
          | {section: $section.key, index: .key, entry: .value, id: $id}] as $matches
        | if ($matches | length) > 1 then error("Multiple Kiln widgets are on the bar") else . end
        | $matches[0] as $widget
        | {widget: ($widget // {}), rest: (if $widget then del(.[$widget.section][$widget.index]) else . end)}') || return 1
    if [[ -n ${1:-} ]]; then
        digest=$(jq -cS '.rest | map_values(select(length > 0))' <<<"$state" | sha256sum) || return 1
        if [[ $1 == capture ]]; then
            printf '%s\n' "$digest" > "$work/layout.sha256" || return 1
            jq -r '(.rest.right // []) | map(if type == "object" then .id else . end)
                | (index("omarchy.tray") | select(. != null) + 1) // length' <<<"$state" > "$work/enable-index" || return 1
            if jq -e '.widget.entry | type == "string"' <<<"$state" >/dev/null; then
                touch "$work/string-entry" || return 1
            fi
        else
            [[ $digest == "$(<"$work/layout.sha256")" ]] || {
                echo "Other Omarchy bar entries changed" >&2
                [[ $1 == report ]] || return 1
            }
        fi
    fi
    jq -ceS '.widget | if (.entry | type) == "string" then .entry = {id} else . end' <<<"$state"
}

restorable_options() {
    jq -e 'all(.entry | keys[]; test("\\A[a-zA-Z0-9_.-]+\\z") and . != "__proto__")' <<<"$previous_bar" >/dev/null
}

restore_missing_entry() {
    local placed section index expected option key value
    restorable_options || return 1
    section=$(jq -er '.section' <<<"$previous_bar") || return 1
    index=$(jq -er '.index' <<<"$previous_bar") || return 1
    [[ $(bar_widget verify) == '{}' ]] || return 1
    original_paths_restored || return 1
    omarchy-bar put "$previous_id" --section "$section" --index "$index" || return 1
    expected=$(jq -cS '.entry = {id}' <<<"$previous_bar") || return 1
    placed=$(bar_widget verify) && [[ $placed == "$expected" ]] || return 1
    while IFS= read -r option; do
        key=$(jq -er '.key' <<<"$option") || return 1
        value=$(jq -c '.value' <<<"$option") || return 1
        expected=$(jq -cS --arg key "$key" --argjson value "$value" '.entry[$key] = $value' <<<"$placed") || return 1
        [[ $expected != "$placed" ]] || continue
        original_paths_restored || return 1
        omarchy-bar set "$previous_id" "$key" "$value" --json || return 1
        placed=$(bar_widget verify) && [[ $placed == "$expected" ]] || return 1
    done < <(jq -c '.entry | objects | del(.id) | to_entries[]' <<<"$previous_bar")
    [[ $placed == "$previous_bar" ]]
}

restore_bar() {
    local placed
    placed=$(bar_widget) || return 1
    [[ $placed == "$previous_bar" ]] && return 0
    if [[ -n $previous_id ]]; then
        if [[ $placed == '{}' ]]; then
            [[ $previous == "$plugins/$previous_id" && $bar_change_pending == true ]] || return 1
            restore_missing_entry
            return
        fi
        [[ $placed == "${edited_bar:-}" ]] || return 1
        original_paths_restored || return 1
        omarchy-bar set "$id" id "$previous_id" || return 1
    else
        [[ $placed == "${edited_bar:-}" ]] || return 1
        [[ $(bar_widget verify) == "$placed" ]] || return 1
        original_paths_restored || return 1
        omarchy-plugin-disable "$id" || return 1
    fi
    placed=$(bar_widget report) && [[ $placed == "$previous_bar" ]]
}

capture_bar() {
    previous_bar=$(bar_widget capture)
    previous_id=$(jq -r '.id // empty' <<<"$previous_bar")
    printf '%s\n' "$previous_bar" > "$work/bar.json"
}

activate_widget() {
    local placed section index enabled=true
    placed=$(bar_widget verify) && [[ $placed == "$previous_bar" ]] || fail "Kiln bar entry changed before activation"
    [[ $previous_id != "$id" ]] || return 0
    if ! published_widget_at "$target" || ! other_widget_absent "$target"; then
        fail "Plugin directory changed before activation"
    fi
    if [[ -n $previous_id ]]; then
        edited_bar=$(jq -cS --arg id "$id" '.id = $id | .entry.id = $id' <<<"$previous_bar")
        bar_change_pending=true
        if [[ -f $work/string-entry ]]; then
            section=$(jq -er '.section' <<<"$previous_bar")
            index=$(jq -er '.index' <<<"$previous_bar")
            omarchy-plugin-disable "$previous_id"
            placed=$(bar_widget verify)
            [[ $placed == '{}' ]] || fail "Omarchy did not remove the old Kiln entry"
            if ! published_widget_at "$target" || ! other_widget_absent "$target"; then
                fail "Plugin directory changed during migration"
            fi
            omarchy-bar put "$id" --section "$section" --index "$index"
        else
            omarchy-bar set "$previous_id" id "$id"
        fi
        placed=$(bar_widget verify)
        [[ $placed == "$edited_bar" ]] || fail "Omarchy changed the Kiln bar placement or settings"
        bar_change_pending=false
    else
        index=$(<"$work/enable-index")
        edited_bar=$(jq -cnS --arg id "$id" --argjson index "$index" '{section:"right", index:$index, id:$id, entry:{id:$id}}')
        omarchy-plugin-enable "$id" --section right --index "$index" || enabled=false
        placed=$(bar_widget verify) || placed=$(bar_widget verify)
        [[ $placed == "$edited_bar" ]] || fail "Omarchy did not activate Kiln at the requested position"
        [[ $enabled == true ]] || fail "Omarchy failed while enabling Kiln"
    fi
}

install_plugin() {
    if [[ $migrating == true ]]; then
        find_widget
        [[ $previous == "$plugins/$legacy" ]] || return 0
        capture_bar
        [[ $previous_id == "$legacy" && ! -e $previous/.migration-started ]] || return 0
        omarchy-plugin-validate "$previous"
        [[ -d $previous/.kiln-next && ! -L $previous/.kiln-next ]] || fail "Missing Kiln migration payload"
        cp -R "$previous/.kiln-next" "$work/new"
        id=$current
        jq -es --arg old "$legacy" '.[0].id == $old and .[0].version == .[1].version' \
            "$previous/manifest.json" "$work/new/manifest.json" >/dev/null || fail "Mismatched Kiln migration payload"
    else
        "$source_dir/scripts/stage-widget.sh" "$work/new"
        id=$(jq -er .id "$source_dir/manifest.json")
    fi
    omarchy-plugin-validate "$work/new"
    [[ $id == "$current" || $id == "$legacy" ]] || fail "Wrong plugin"
    [[ $(jq -er .id "$work/new/manifest.json") == "$id" ]] || fail "Wrong plugin"
    [[ -f $work/new/.kiln-install && ! -L $work/new/.kiln-install ]] || fail "Missing Kiln widget marker"
    check_widget_owner "$work/new"
    exec {staged_fd}<"$work/new/"
    ln "$work/new/.kiln-install" "$work/widget-marker"
    target=$plugins/$id
    if [[ $migrating == false ]]; then
        find_widget
        capture_bar
    fi
    if [[ -f $work/string-entry && $previous_id != "$id" && $previous != "$plugins/$previous_id" ]]; then
        fail "Cannot restore the bare $previous_id bar entry without its plugin. Remove the stale entry before installing."
    fi
    save_widget
    if [[ $migrating == true ]]; then
        mkdir "$work/old/.migration-started"
    else
        local bin=$HOME/.local/bin/kiln
        if [[ -f $bin || -L $bin ]]; then cp -a "$bin" "$work/bin"; fi
        if [[ -f $marker ]]; then cp -a "$marker" "$work/marker"; fi
        "$source_dir/scripts/install-core.sh"
    fi
    installed=true
    other_widget_absent "$target" || fail "Another Kiln plugin appeared during installation"
    mv -Tn "$work/new" "$target"
    [[ ! -d $work/new ]] || fail "Plugin directory appeared during installation"
    published=true
    [[ $(bar_widget verify) == "$previous_bar" ]] || fail "Kiln bar entry changed before rescan"
    bar_change_pending=true
    omarchy-shell shell rescanPlugins >/dev/null
    [[ $(bar_widget verify) == "$previous_bar" ]] || fail "Kiln bar entry changed before activation"
    bar_change_pending=false
    for ((attempt=0; attempt<40; attempt++)); do
        if omarchy-plugin-list --json | jq -e --arg id "$id" 'any(.[]; .id == $id)' >/dev/null; then
            activate_widget
            other_widget_absent "$target" || fail "Another Kiln plugin appeared during installation"
            published_widget_at "$target" || fail "Plugin directory changed during installation"
            return
        fi
        sleep 0.05
    done
    fail "Omarchy did not discover Kiln"
}

uninstall_widget() {
    find_widget
    [[ -n $previous ]] || fail "Kiln widget is not installed"
    local removed=${previous##*/} placed
    work=$(mktemp -d "$plugins/.$removed.bak.XXXXXXXX")
    trap cleanup EXIT
    capture_bar
    [[ -z $previous_id || $previous_id == "$removed" ]] ||
        fail "Kiln bar entry $previous_id differs from installed widget $removed. Run the widget installer to reconcile them."
    save_widget
    placed=$(bar_widget verify) && [[ $placed == "$previous_bar" ]] || fail "Kiln bar entry changed during uninstall"
    widget_paths_absent || fail "Another Kiln plugin appeared during uninstall"
    if [[ -n $previous_id ]]; then
        bar_change_pending=true
        omarchy-plugin-disable "$removed" || echo "Disable reported an error. Checking the bar layout." >&2
        placed=$(bar_widget verify)
        [[ $placed == '{}' ]] || fail "Omarchy did not disable Kiln"
    fi
    widget_paths_absent || fail "Another Kiln plugin appeared during uninstall"
    trap - EXIT
    echo "Removed $removed. Backup kept in $work/old"
    omarchy-shell shell rescanPlugins >/dev/null ||
        echo "Plugin rescan failed. Retry with omarchy-shell shell rescanPlugins." >&2
}

main() {
    if [[ ${1:-} != --version && $# -gt 1 ]]; then fail "Unexpected arguments"; fi
    mkdir -p "$HOME/.local/bin"
    exec 9>>"$HOME/.local/bin/.kiln-update.lock"
    flock -n 9 || fail "Another Kiln installation is running"
    case "${1:-}" in
        --uninstall) uninstall_widget; return ;;
        --migrate-widget) migrating=true ;;
        --help|-h) echo "install.sh [--release | --version X.Y.Z | --uninstall]"; return ;;
        --release) source_dir="" ;;
        --version) [[ $# == 2 ]] || fail "Expected X.Y.Z"; source_dir="" ;;
        "") ;;
        *) fail "Unknown option: $1" ;;
    esac
    mkdir -p "$plugins"
    work=$(mktemp -d "$plugins/.kiln.XXXXXXXX")
    trap cleanup EXIT
    if [[ -z $source_dir && $migrating == false ]]; then
        local v=${2:-}
        download "${v:+v${v#v}}"
    fi
    install_plugin
}

main "$@"
