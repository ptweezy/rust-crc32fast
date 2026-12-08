# Keeps the best time per cell over several runs of the harness in quiet mode. -v hdr="old v1 ...".
BEGIN { nh = split(hdr, h, " ") }
{ k = $1; if (!(k in o)) { o[k] = ++n } for (i = 2; i <= NF; i++) { v = $i + 0; if (!((k, i) in m) || v < m[k, i]) m[k, i] = v } }
END {
  printf "%9s", "bytes"; for (i = 1; i <= nh; i++) printf " %9s", h[i] " ns"; for (i = 2; i <= nh; i++) printf " %7s", h[i] " x"; printf "\n"
  for (k in o) ord[o[k]] = k
  for (j = 1; j <= n; j++) { k = ord[j]; printf "%9d", k; for (i = 2; i <= nh + 1; i++) printf " %9.1f", m[k, i]; for (i = 3; i <= nh + 1; i++) printf " %6.2fx", m[k, 2] / m[k, i]; printf "\n" }
}
