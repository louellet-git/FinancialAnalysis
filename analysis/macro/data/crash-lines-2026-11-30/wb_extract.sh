#!/bin/sh
# usage: wb_extract.sh XLSX  -> stdout: month,crude_avg,crude_brent,crude_dubai,crude_wti,gold  (monthly averages; blank = none)
# One-time script: reads sheet "Monthly Prices" (sheet2.xml) and sharedStrings.xml of the World Bank CMO file.
X="$1"
unzip -p "$X" xl/sharedStrings.xml | tr "\n\r" "  " | sed 's/<si>/\n<si>/g' | awk 'NR>1{s=$0; gsub(/<[^>]*>/,"",s); print NR-2 "\t" s}' > "${TMPDIR:-/tmp}/wb_ss.tsv"
unzip -p "$X" xl/worksheets/sheet2.xml | sed 's/<c r="/\n/g' | awk -v ss="${TMPDIR:-/tmp}/wb_ss.tsv" '
BEGIN{while((getline l<ss)>0){split(l,a,"\t"); S[a[1]]=a[2]}}
NR>1{ ref=$0; sub(/".*/,"",ref); col=ref; gsub(/[0-9]/,"",col); row=ref; gsub(/[A-Z]/,"",row);
  t=""; if(match($0,/ t="[a-z]+"/)) t=substr($0,RSTART+4,RLENGTH-5);
  v=""; if(match($0,/<v>[^<]*<\/v>/)) v=substr($0,RSTART+3,RLENGTH-7);
  if(t=="s") v=S[v];
  print row "\t" col "\t" v }' > "${TMPDIR:-/tmp}/wb_cells.tsv"
awk -F'\t' '
$1==5{h[$2]=$3}
$1==6{u[$2]=$3}
{ if($2=="A" && $3 ~ /^[0-9][0-9][0-9][0-9]M[0-9][0-9]$/) m[$1]=$3; val[$1,$2]=$3 }
END{ for(c in h) if(h[c] ~ /^(Crude oil, average|Crude oil, Brent|Crude oil, Dubai|Crude oil, WTI|Gold)$/) { name[c]=h[c]; print "#col " c " " h[c] " " u[c] > "/dev/stderr" }
  print "month,crude_avg,crude_brent,crude_dubai,crude_wti,gold"
  for(r in m){ line=m[r]; split("Crude oil, average|Crude oil, Brent|Crude oil, Dubai|Crude oil, WTI|Gold",N,"|");
    for(i=1;i<=5;i++){ x=""; for(c in name) if(name[c]==N[i]) x=val[r,c]; if(x=="…"||x=="..")x=""; line=line "," x }
    print line } }' "${TMPDIR:-/tmp}/wb_cells.tsv" | sort
