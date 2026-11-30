BEGIN{FS=","}
# VIX columns: a local run only. The committed catastrophes.csv leaves them empty (Cboe terms, owner decision 2026-11-30).
FILENAME==ARGV[1]{v[$1]=$2; vd[++nv]=$1; vi[$1]=nv; next}
FILENAME==ARGV[2]{n++; d[n]=$1; c[n]=$2; l[n]=$3; next}
{ split($0,e," "); id=e[1]; a=e[2]; b=e[3]; z=e[4];
  pk=0; for(i=1;i<=n;i++){ if(d[i]>=a && d[i]<=b && (pk==0||c[i]>c[pk])) pk=i }
  tr=pk; for(i=pk;i<=n && d[i]<=z;i++) if(c[i]<c[tr]) tr=i
  end=tr+21; if(end>n) end=n
  w1=0;wd="";wl=0;wld="";w5=0;w10=0;w21=0;w45=0
  for(i=pk+1;i<=end;i++){ r=c[i]/c[i-1]-1; if(r<w1){w1=r;wd=d[i]} il=l[i]/c[i-1]-1; if(il<wl){wl=il;wld=d[i]}
    if(i-5>=1){x=c[i]/c[i-5]-1; if(x<w5)w5=x} if(i-10>=1){x=c[i]/c[i-10]-1; if(x<w10)w10=x}
    if(i-21>=1){x=c[i]/c[i-21]-1; if(x<w21)w21=x} if(i-45>=1){x=c[i]/c[i-45]-1; if(x<w45)w45=x} }
  vb=v[d[pk]]; vm=0; for(i=pk;i<=tr;i++) if(v[d[i]]+0>vm) vm=v[d[i]]+0
  va=""; if(tr+21<=n && (d[tr+21] in v)) va=sprintf("%.1f",v[d[tr+21]])
  rec=""; for(i=tr;i<=n;i++) if(c[i]>=c[pk]){rec=d[i]; break}
  rd=(rec==""?"":i-pk)
  kf=(tr+21<=n?d[tr+21]:""); ml=l[pk]; mld=d[pk]; for(i=pk;i<=n && d[i]<=z;i++) if(l[i]<ml){ml=l[i];mld=d[i]}
  printf "%s,%s,%s,%.1f,%d,%s,%.1f,%s,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%s,%s,%s,%s,%.1f,%s\n", id,d[pk],d[tr],(c[tr]/c[pk]-1)*100,tr-pk,wd,w1*100,wld,wl*100,w5*100,w10*100,w21*100,w45*100,vb,vm,vm-vb,va,rec,rd,kf,(ml/c[pk]-1)*100,mld }
