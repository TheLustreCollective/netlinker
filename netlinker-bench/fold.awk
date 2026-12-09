BEGIN { columns = 1 }

/^events:/ { for (i = 2; i <= NF; i++) if ($i == "Ir") ir = i - 1 }

/^positions:/ { columns = NF - 1 }

/^c?fn=/ { name = resolve(substr($0, index($0, "=") + 1)) }

/^fn=/ { fn = name }

/^calls=/ { call = 1 }

/^[0-9+*-]/ { if (call) call = 0; else self[fn] += $(columns + ir) }

END {
    if (!ir) {
        print "fold.awk: the dump has no Ir event" > "/dev/stderr"

        exit 1
    }

    for (f in self) if (self[f] > 0) print stack(f), self[f]
}

function resolve(value,    id) {
    if (value !~ /^\(/) return value

    id = substr(value, 1, index(value, ")"))

    if (length(value) > length(id)) names[id] = substr(value, length(id) + 2)

    return names[id]
}

# A context is `fn'caller'caller…`; with --separate-recs a number after `'` is the recursion depth of the
# name before it, not a caller.
function stack(context,    parts, frames, n, k, i, folded) {
    n = split(context, parts, "'")

    for (i = 1; i <= n; i++) {
        if (k && parts[i] ~ /^[0-9]+$/) frames[k] = frames[k] "'" parts[i]
        else frames[++k] = parts[i]
    }

    folded = frames[k]

    for (i = k - 1; i >= 1; i--) folded = folded ";" frames[i]

    return folded
}
