# M4: the high-minus-low spread of the Kenneth French portfolios formed on CF/P, E/P or BE/ME.
# Usage: awk -f spread.awk -v NAME=cfp -v SECTION="Value Weight Returns -- Monthly" -v LO=3 -v HI=5 regimes.csv catastrophes.csv Portfolios_Formed_on_X.csv
# LO, HI = columns of the low and high portfolio (3 and 5: Lo 30 and Hi 30; 11 and 20: Lo 10 and Hi 10).
# Spread s = high less low, monthly, percent. Output (stdout): name,section,group,first,last,months,ann_mean_pct,t_stat,share_years_positive,max_dd_pct,dd_peak,dd_trough,dd_months_to_recover
# The row windows_below_2017_2025_of_108m puts the count of 108-month windows (months column) and the count of windows with a lower mean (share column) as integers.
BEGIN{FS=","}
FILENAME==ARGV[1]{ if($2=="recession"){nr++; rs[nr]=substr($3,1,7); re[nr]=substr($4,1,7)} next }
FILENAME==ARGV[2]{ if($0 ~ /^#/ || $1=="id" || $3=="") next; nc++; cid[nc]=$1; cs[nc]=substr($3,1,7); ce[nc]=substr($4,1,7); next }
{ sub(/\r$/,"") }
/^ *[A-Za-z]/{ insec = (index($0, SECTION)>0); next }
insec && $1 ~ /^[0-9]{6}$/{ lo=$LO+0; hi=$HI+0; if(lo<=-99 || hi<=-99) next; n++; ym[n]=substr($1,1,4)"-"substr($1,5,2); s[n]=hi-lo }
function stats(g, a, b,   i,c,m,v,yr,ys,yp,ny,w,pk,pkd,dd,mdd,mpk,mtr,rec,tr,j){
  c=0; m=0; for(i=1;i<=n;i++) if(sel(i,g,a,b)){c++; m+=s[i]} if(c<2) return; m/=c
  v=0; for(i=1;i<=n;i++) if(sel(i,g,a,b)) v+=(s[i]-m)^2; v/=(c-1)
  delete ys; for(i=1;i<=n;i++) if(sel(i,g,a,b)) ys[substr(ym[i],1,4)]+=s[i]
  ny=0; yp=0; for(yr in ys){ny++; if(ys[yr]>0) yp++}
  # drawdown of the cumulative long-short value (1+s/100 each month) over the selected months
  w=1; pk=1; pkd=""; mdd=0; mpk=""; mtr=""; first=""; last=""
  for(i=1;i<=n;i++) if(sel(i,g,a,b)){ if(first=="") first=ym[i]; last=ym[i]; w*=1+s[i]/100; if(w>pk){pk=w; pkd=ym[i]} dd=w/pk-1; if(dd<mdd){mdd=dd; mpk=pkd; mtr=ym[i]} }
  rec="not yet"; if(mtr!=""){ w=1; pkv=1; seen=0; cnt=0
    for(i=1;i<=n;i++) if(sel(i,g,a,b)){ w*=1+s[i]/100; if(ym[i]==mpk) pkv=w; if(ym[i]==mtr) seen=1; if(seen){cnt++; if(w>=pkv && ym[i]!=mtr){rec=cnt-1; break}} } }
  if(mpk=="") mpk="start"
  if(g!="all" && g!="window"){ mdd=0; mpk=""; mtr=""; rec="" }
  printf "%s,%s,%s,%s,%s,%d,%.2f,%.2f,%.2f,%s,%s,%s,%s\n", NAME,SECTION,g,first,last,c,m*12,m/sqrt(v/c),(ny?yp/ny:0),(g=="all"||g=="window")?sprintf("%.1f",mdd*100):"",mpk,mtr,rec }
function inrec(t,  k){ for(k=1;k<=nr;k++) if(t>=rs[k] && t<=re[k]) return 1; return 0 }
function incat(t,  k){ for(k=1;k<=nc;k++) if(t>=cs[k] && t<=ce[k]) return 1; return 0 }
function sel(i,g,a,b){ if(g=="all") return 1; if(g=="window") return ym[i]>=a && ym[i]<=b; if(g=="recession") return inrec(ym[i]); if(g=="expansion_from_1980") return ym[i]>="1980-01" && !inrec(ym[i]); if(g=="crash_peak_to_low") return incat(ym[i]); return 0 }
END{
  stats("all")
  for(dec=1950; dec<=2020; dec+=10) stats("window", sprintf("%d-01",dec), sprintf("%d-12",dec+9))
  stats("window","2017-01","2025-12"); stats("window","2018-01","2025-12"); stats("window","2000-01","2026-12")
  stats("recession"); stats("expansion_from_1980"); stats("crash_peak_to_low")
  # rank of the 2017-2025 window among all 108-month windows (mean spread)
  k=0; for(i=108;i<=n;i++){ t=0; for(j=i-107;j<=i;j++) t+=s[j]; k++; r[k]=t/108; if(ym[i]=="2025-12") me=t/108 }
  below=0; for(j=1;j<=k;j++) if(r[j]<me) below++
  printf "%s,%s,windows_below_2017_2025_of_108m,,,%d,%.2f,,%d,,,,\n", NAME,SECTION,k,me*12,below
}
