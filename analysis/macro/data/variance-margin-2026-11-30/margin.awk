BEGIN{FS=","; OFS=","}
FILENAME==ARGV[1]{vix[$1]=$2; next}
FILENAME==ARGV[2]{ns++; ss[ns]=$1; se[ns]=$2; next}
FILENAME==ARGV[3]{ne++; eid[ne]=$1; epk[ne]=$2; etr[ne]=$3; ewd[ne]=$4; next}
{n++; d[n]=$1; c[n]=$2; idx[$1]=n}
function rv(i,   k,s2,r){ s2=0; for(k=i;k<=i+20;k++){r=log(c[k]/c[k-1]); s2+=r*r} return sqrt(252/21*s2)*100 }
function rvd(i,   k,s,s2,r,m){ s=0;s2=0; for(k=i;k<=i+20;k++){r=log(c[k]/c[k-1]); s+=r; s2+=r*r} m=s/21; return sqrt((s2-21*m*m)/20)*sqrt(252)*100 }
function vbefore(i){ return (d[i-1] in vix) ? vix[d[i-1]]+0 : -1 }
END{
  # after-crash days: 63 trading days after each trough
  for(e=1;e<=ne;e++) if(etr[e] in idx) for(k=idx[etr[e]]+1;k<=idx[etr[e]]+63 && k<=n;k++) after[k]=1
  print "month,start,vix_start,rv_21d,diff_pts,diff_var,regime_stress,regime_after_crash,rv_21d_demeaned" > (O"/monthly.csv")
  m=0
  for(i=2;i<=n-20;i++){ if(substr(d[i],1,7)==substr(d[i-1],1,7)) continue
    v=vbefore(i); if(v<0) continue
    r=rv(i); m++; M[m]=substr(d[i],1,7); V[m]=v; Rv[m]=r; D[m]=v-r; DV[m]=v*v-r*r
    st=0; for(s=1;s<=ns;s++) if(d[i]>=ss[s] && d[i]<=se[s]) st=1
    ST[m]=st; AF[m]=(i in after)?1:0
    printf "%s,%s,%.2f,%.2f,%.2f,%.1f,%d,%d,%.2f\n", M[m],d[i],v,r,D[m],DV[m],st,AF[m],rvd(i) > (O"/monthly.csv") }
  # quintile cuts of VIX at the start
  for(k=1;k<=m;k++) srt[k]=V[k]; isort(srt,m)
  for(q=1;q<=4;q++) cut[q]=srt[int(m*q/5)]
  out=O"/variance_margin.csv"
  print "group_kind,group,months,share_vix_above_rv,mean_diff_pts,median_diff_pts,p05_diff_pts,min_diff_pts,min_month,mean_diff_var,share_loss_over_2x_median" > out
  agg("all","all", "1")
  for(k=1;k<=m;k++) yrs[substr(M[k],1,4)]=1
  for(y=1990;y<=2030;y++) if((y"") in yrs) agg("year",y,"Y"y)
  agg("regime","calm_from_2016","CALM"); agg("regime","stress_vix","STRESS"); agg("regime","after_crash","AFTER")
  for(q=1;q<=5;q++) agg("vix_quintile",q,"Q"q)
  # events: before = 21-day window ending at the peak; crash = window starting 10 days before the worst day; after = window starting the day after the trough
  for(e=1;e<=ne;e++){
    if(!(epk[e] in idx)) continue
    ev(eid[e],"before_peak",idx[epk[e]]-20); if(ewd[e] in idx) ev(eid[e],"around_worst_day",idx[ewd[e]]-10); if(etr[e] in idx) ev(eid[e],"after_trough",idx[etr[e]]+1)
  }
}
function inq(k,q){ if(q==1) return V[k]<=cut[1]; if(q==5) return V[k]>cut[4]; return V[k]>cut[q-1] && V[k]<=cut[q] }
function sel(k,code){ if(code=="1")return 1; if(substr(code,1,1)=="Y") return substr(M[k],1,4)==substr(code,2);
  if(code=="CALM") return !ST[k] && !AF[k] && substr(M[k],1,4)>="2016"; if(code=="STRESS") return ST[k]; if(code=="AFTER") return AF[k];
  if(substr(code,1,1)=="Q") return inq(k,substr(code,2)+0); return 0 }
function agg(kind,g,code,   k,cnt,up,s,sv,a,mn,mm,j,med,p05,big){ cnt=0;up=0;s=0;sv=0;mn=1e9;delete a
  for(k=1;k<=m;k++) if(sel(k,code)){cnt++; a[cnt]=D[k]; s+=D[k]; sv+=DV[k]; if(D[k]>0)up++; if(D[k]<mn){mn=D[k];mm=M[k]}}
  if(cnt==0) return; isort(a,cnt); med=(cnt%2)?a[(cnt+1)/2]:(a[cnt/2]+a[cnt/2+1])/2; j=int(0.05*cnt); if(j<1)j=1; p05=a[j]
  big=0; for(k=1;k<=cnt;k++) if(a[k] < -2*med) big++
  printf "%s,%s,%d,%.3f,%.2f,%.2f,%.2f,%.2f,%s,%.1f,%.3f\n", kind,g,cnt,up/cnt,s/cnt,med,p05,mn,mm,sv/cnt,big/cnt >> (O"/variance_margin.csv") }
function ev(id,w,i,   v,r){ if(i<2||i+20>n) return; v=vbefore(i); if(v<0) return; r=rv(i)
  printf "event,%s:%s,1,%d,%.2f,%.2f,,,%s,%.1f,\n", id,w,(v>r),v-r,v-r,d[i],v*v-r*r >> (O"/variance_margin.csv") }
function isort(arr,cnt,   i,j,t){ for(i=2;i<=cnt;i++){t=arr[i]; j=i-1; while(j>=1 && arr[j]>t){arr[j+1]=arr[j]; j--} arr[j+1]=t} }
