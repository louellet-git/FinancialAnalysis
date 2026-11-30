# usage: awk -v W=WORKDIR -f lines.awk catastrophes.csv > rows (unsorted)  -- see run.sh
function load(f, arr,   l,a){ while((getline l < f)>0){ split(l,a," "); n++; d[n]=a[1]; c[n]=a[2]; ix[a[1]]=n } close(f) }
function pct(x){ return sprintf("%.2f", x*100) }
# zero yield (percent) of maturity m years on GSW row g: linear between the yearly columns; m below 1: SVENY01; "NA" if a column is missing
function yld(g,m,  k,f,y1,y2){ if(m<=1) return Y[g,1]; if(m>=30) return Y[g,30]; k=int(m); f=m-k; y1=Y[g,k]; y2=Y[g,k+1]; if(y1=="NA"||y2=="NA") return "NA"; return y1+f*(y2-y1) }
function gsw(date,  lo,hi,m){ # last GSW row at or before date
  lo=1; hi=ng; r=0
  while(lo<=hi){ m=int((lo+hi)/2); if(gd[m]<=date){r=m; lo=m+1} else hi=m-1 }
  return r }
function emit(ev,win,s,e,line,ret,basis,src,kf,ref,   vs){
  vs = (ref=="") ? "" : sprintf("%.2f", ret-ref)
  printf "%s,%s,%s,%s,%s,%.2f,%s,%s,%s,%s\n", ev,win,s,e,line,ret,vs,basis,src,kf }
BEGIN{
  FS=","; load(W "/spy.txt")
  while((getline l < (W "/gsw.txt"))>0){ split(l,a," "); gd[++ng]=a[1]; for(k=1;k<=30;k++) Y[ng,k]=a[k+1] } close(W "/gsw.txt")
  while((getline l < (W "/qqq_y.txt"))>0){ split(l,a," "); Q[a[1]]=a[2] } close(W "/qqq_y.txt")
  while((getline l < (W "/wb.csv"))>0){ split(l,a,","); m=a[1]; wo[m]=a[2]; wg[m]=a[6] } close(W "/wb.csv")
  while((getline l < (W "/closes.txt"))>0){ split(l,a," "); P[a[1],a[2]]=a[3] } close(W "/closes.txt")
  while((getline l < (W "/closes_m.txt"))>0){ split(l,a," "); P[a[1],a[2]]=a[3] } close(W "/closes_m.txt")
  while((getline l < (W "/members.txt"))>0){ split(l,a,"|"); nm++; mt[nm]=a[1]; ms[nm]=a[2]; sec[a[2]]=1 } close(W "/members.txt")
  fund["Communication Services"]="XLC"; fund["Consumer Discretionary"]="XLY"; fund["Consumer Staples"]="XLP"; fund["Energy"]="XLE"
  fund["Financials"]="XLF"; fund["Health Care"]="XLV"; fund["Industrials"]="XLI"; fund["Information Technology"]="XLK"
  fund["Materials"]="XLB"; fund["Real Estate"]="XLRE"; fund["Utilities"]="XLU"
  SRC_SPY="data store trading/SPY_1d.csv + SPY/prices.json"
  SRC_GSW="data store rates/gsw_feds200628.csv (Federal Reserve staff GSW curve)"
  SRC_WB="data store commodity/worldbank/CMO-Historical-Data-Monthly_2026-11-26.xlsx (World Bank CMO)"
}
FNR==1 || /^#/ || /^id,/ {next}
$1=="1987-10" {next}
{ ev=$1; pk=$3; tr=$4; wd=$7; kf=$24
  if(!(pk in ix)||!(tr in ix)||!(wd in ix)){ print "event dates not in SPY: " ev > "/dev/stderr"; next }
  nw=0
  W_n[++nw]="day";            S[nw]=d[ix[wd]-1]; E[nw]=wd
  W_n[++nw]="week";           S[nw]=d[ix[wd]-5]; E[nw]=wd
  W_n[++nw]="month";          S[nw]=d[ix[tr]-21]; E[nw]=tr
  W_n[++nw]="peak_to_trough"; S[nw]=pk; E[nw]=tr
  for(w=1;w<=nw;w++){ s=S[w]; e=E[w]; win=W_n[w]
    spy=c[ix[e]]/c[ix[s]]-1
    emit(ev,win,s,e,"SPY",spy*100,"price close to close; the index (SPY)",SRC_SPY,kf,spy*100)
    # GSW zero-coupon returns: bond bought at a with maturity T, valued at b with remaining maturity T-t
    gs=gsw(s); ge=gsw(e)
    if(gs>0 && ge>0){ t=(mkt(e)-mkt(s))/365.25
      for(k=1;k<=2;k++){ T=(k==1?10:30); ya=Y[gs,T]; yb=yld(ge,T-t)
        if(ya=="NA"||yb=="NA") continue
        r=exp(-(yb/100)*(T-t)+(ya/100)*T)-1
        emit(ev,win,s,e,"UST" T "y_zero",r*100, "model price from GSW zero yields; " T "y zero-coupon; " (T==30?"proxy of TLT (long Treasury fund)":"proxy of a 10-year Treasury fund") "; GSW row of the date or the last row before; a coupon bond or fund of the same maturity has a shorter duration and moves less",SRC_GSW,kf,spy*100) } }
    # World Bank monthly (peak_to_trough and month only)
    if(win=="month"||win=="peak_to_trough"){ ms_=substr(s,1,4) "M" substr(s,6,2); me_=substr(e,1,4) "M" substr(e,6,2)
      if(ms_!=me_){
        if((ms_ in wg)&&(me_ in wg)&&wg[ms_]!=""&&wg[me_]!="") emit(ev,win,s,e,"gold_monthly",(wg[me_]/wg[ms_]-1)*100,"monthly average (" ms_ " to " me_ "); proxy (monthly average) of gold; smooths the worst value (lower bound); not comparable with daily rows",SRC_WB,kf,"")
        if((ms_ in wo)&&(me_ in wo)&&wo[ms_]!=""&&wo[me_]!="") emit(ev,win,s,e,"oil_monthly",(wo[me_]/wo[ms_]-1)*100,"monthly average (" ms_ " to " me_ "); crude oil average of Brent Dubai WTI; proxy (monthly average) of oil; smooths the worst value (lower bound); not comparable with daily rows",SRC_WB,kf,"")
      } else skipped_same_month++ }
    # daily funds
    nf=split("GLD UUP QQQ SMH",F," ")
    for(k=1;k<=nf;k++){ t_=F[k]; if(((t_,s) in P)&&((t_,e) in P)){ r=P[t_,e]/P[t_,s]-1
        emit(ev,win,s,e,t_,r*100,"Nasdaq close of the fund (split-adjusted; price only); the fund itself",
          "data store " t_ "/prices.json (Nasdaq)",kf,spy*100) } }
    # QQQ: Yahoo daily bars of the store (from 1999-03-10) where the Nasdaq file lacks a date of the window
    if(!(("QQQ",s) in P && ("QQQ",e) in P) && (s in Q) && (e in Q)){ r=Q[e]/Q[s]-1
      emit(ev,win,s,e,"QQQ",r*100,"Yahoo daily bars of the store (price only); the fund itself","data store trading/QQQ_1d.csv (Yahoo)",kf,spy*100) }
    # sector baskets
    for(sc in sec){ sum=0; cnt=0; tot=0
      for(i=1;i<=nm;i++) if(ms[i]==sc){ tot++
        if(((mt[i],s) in P)&&((mt[i],e) in P)){ r=P[mt[i],e]/P[mt[i],s]-1; sum+=r; cnt++
          if(r>3||r<-0.9) print "odd member return " ev " " win " " mt[i] " " s " " e " " r > "/dev/stderr" } }
      if(cnt>0){ nsr++; if(cnt<tot){ ndrop++; sh=(tot-cnt)/tot; if(sh>mx){mx=sh; mxs=ev " " win " " sc} } }
      if(cnt>0) emit(ev,win,s,e,"sector:" sc,(sum/cnt)*100,"equal weight of " cnt " of " tot " today's members of the S&P 500 sector (price only); today's names (survivorship: falls understated); proxy of the sector fund (" fund[sc] ")",
        "data store prices.json of the members (Nasdaq) + rust/mapcheck/universe/sp500.txt",kf,spy*100) }
  } }
function mkt(date,   y,m,dd,a,yy,mm){ # days from 1970-01-01 (civil date)
  y=substr(date,1,4)+0; m=substr(date,6,2)+0; dd=substr(date,9,2)+0
  y -= (m<=2); era=int(y/400); yoe=y-era*400; doy=int((153*(m+(m>2?-3:9))+2)/5)+dd-1
  doe=yoe*365+int(yoe/4)-int(yoe/100)+doy; return era*146097+doe-719468 }
END{ print "same-month monthly windows skipped: " skipped_same_month > "/dev/stderr"; print "sector rows " nsr ", with a dropped member " ndrop ", max share dropped " mx " (" mxs ")" > "/dev/stderr" }
