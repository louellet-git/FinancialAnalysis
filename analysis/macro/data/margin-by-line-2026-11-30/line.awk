# X4: the margin of one line (implied volatility index against the realised volatility of its fund), and the timing of its worst months against the S&P 500 (X3 monthly table).
# Usage: awk -f line.awk -v LINE=name -v IMP=index -v UND=fund -v O=outdir spx_monthly.csv implied.csv fund.csv
BEGIN{FS=","; OFS=","}
FILENAME==ARGV[1]{ if(FNR>1){ sd[$1]=$5+0 } ; next}
FILENAME==ARGV[2]{ iv[$1]=$2; next}
{ n++; d[n]=$1; c[n]=$2 }
function rv(i,   k,s2,r){ s2=0; for(k=i;k<=i+20;k++){r=log(c[k]/c[k-1]); s2+=r*r} return sqrt(252/21*s2)*100 }
function isort(arr,cnt,   i,j,t){ for(i=2;i<=cnt;i++){t=arr[i]; j=i-1; while(j>=1 && arr[j]>t){arr[j+1]=arr[j]; j--} arr[j+1]=t} }
END{
  m=0
  for(i=2;i<=n-20;i++){ if(substr(d[i],1,7)==substr(d[i-1],1,7)) continue
    if(!(d[i-1] in iv)) continue
    v=iv[d[i-1]]+0; r=rv(i); m++; M[m]=substr(d[i],1,7); D[m]=v-r; DV[m]=v*v-r*r
    printf "%s,%s,%s,%.2f,%.2f,%.2f\n", LINE,M[m],d[i],v,r,D[m] >> (O"/line_monthly.csv") }
  if(m==0) exit
  cnt=0; up=0; s=0; sv=0; mn=1e9
  for(k=1;k<=m;k++){ a[k]=D[k]; s+=D[k]; sv+=DV[k]; if(D[k]>0)up++; if(D[k]<mn){mn=D[k];mm=M[k]} }
  isort(a,m); med=(m%2)?a[(m+1)/2]:(a[m/2]+a[m/2+1])/2; j=int(0.05*m); if(j<1)j=1; p05=a[j]
  big=0; for(k=1;k<=m;k++) if(D[k] < -2*med) big++
  # common months with the S&P 500
  nc=0; for(k=1;k<=m;k++) if(M[k] in sd){ nc++; X[nc]=D[k]; Y[nc]=sd[M[k]]; CM[nc]=M[k] }
  mx=0;my=0; for(k=1;k<=nc;k++){mx+=X[k];my+=Y[k]} mx/=nc; my/=nc
  sxy=0;sxx=0;syy=0; for(k=1;k<=nc;k++){sxy+=(X[k]-mx)*(Y[k]-my); sxx+=(X[k]-mx)^2; syy+=(Y[k]-my)^2}
  corr=(sxx>0&&syy>0)?sxy/sqrt(sxx*syy):1
  kk=int(nc/10+0.999999)
  for(k=1;k<=nc;k++){bx[k]=X[k]; by[k]=Y[k]} isort(bx,nc); isort(by,nc); tx=bx[kk]; ty=by[kk]
  both=0; rich=0; delete w; nw=0
  for(k=1;k<=nc;k++){ if(Y[k]<=ty){ nw++; w[nw]=X[k]; if(X[k]>0) rich++; if(X[k]<=tx) both++ } }
  isort(w,nw); wmed=(nw%2)?w[(nw+1)/2]:(w[nw/2]+w[nw/2+1])/2
  printf "%s,%s,%s,%s,%s,%d,%.3f,%.2f,%.2f,%.2f,%.2f,%s,%.1f,%.3f,%d,%.2f,%d,%.3f,%.2f,%.3f\n", LINE,IMP,UND,M[1],M[m],m,up/m,s/m,med,p05,mn,mm,sv/m,big/m,nc,corr,kk,both/nw,wmed,rich/nw >> (O"/margin_by_line.csv")
}
