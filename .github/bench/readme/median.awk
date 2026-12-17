# Median of each cell over the harness's processes; prints ns, then GB/s (bytes per ns).
BEGIN { split("crc crc16 crc-fast baseline crc32fast", h, " "); nh = 5 }
/^ *[0-9]+ / {
  k = $1; if (!(k in o)) { o[k] = ++n; ord[n] = k }
  for (i = 2; i <= NF; i++) { c = ++cnt[k, i]; v[k, i, c] = $i + 0 }
}
function med(k, i,    c, a, x, y, t) {
  c = cnt[k, i]
  for (x = 1; x <= c; x++) a[x] = v[k, i, x]
  for (x = 2; x <= c; x++) { t = a[x]; for (y = x - 1; y >= 1 && a[y] > t; y--) a[y + 1] = a[y]; a[y + 1] = t }
  return c % 2 ? a[(c + 1) / 2] : (a[c / 2] + a[c / 2 + 1]) / 2
}
END {
  printf "%9s", "bytes"; for (i = 1; i <= nh; i++) printf " %10s", h[i]; printf "   (ns, median of %d)\n", cnt[ord[1], 2]
  for (j = 1; j <= n; j++) { k = ord[j]; printf "%9d", k; for (i = 2; i <= nh + 1; i++) printf " %10.2f", med(k, i); printf "\n" }
  printf "%9s", "bytes"; for (i = 1; i <= nh; i++) printf " %10s", h[i]; printf "   (GB/s)\n"
  for (j = 1; j <= n; j++) { k = ord[j]; printf "%9d", k; for (i = 2; i <= nh + 1; i++) printf " %10.2f", k / med(k, i); printf "\n" }
}
