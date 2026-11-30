BEGIN{FS=","}
FILENAME==ARGV[1]{ if(FNR>1){split($1,a,"-"); tb[a[1]"-"a[2]]=$2} next}
FNR==1{next}
{m=$1; P[m]=$2; D=$3; if(D!="")lastD[m]=D; else lastD[m]=ld; ld=lastD[m]; y[m]=$6; ord[++n]=m}
END{
 for(i=2;i<=n;i++){m=ord[i];p=ord[i-1]; split(m,a,"-"); yr=a[1]+0; mo=a[2]+0;
  if(mo==1 && yr==2026) ; 
  rs=(P[m]+lastD[m]/12)/P[p]-1;
  c=y[p]/100; yn=y[m]/100; N=19.8333*0+9.91667; # semiannual approx
  # price of par bond at yield yn, remaining N years, coupon c, semiannual
  k=int(N*2+0.5); r=yn/2; cp=c/2*100;
  pv=0; for(j=1;j<=k;j++) pv+=cp/((1+r)^j); pv+=100/((1+r)^k);
  rb=(pv+c*100/12)/100-1;
  rt=(m in tb)? tb[m]/1200 : "NA";
  S_[yr]=(S_[yr]==""?1:S_[yr])*(1+rs); B_[yr]=(B_[yr]==""?1:B_[yr])*(1+rb);
  if(rt=="NA"||T_[yr]=="NA"){T_[yr]="NA"} else T_[yr]=(T_[yr]==""?1:T_[yr])*(1+rt);
  cnt[yr]++}
 split("1872 2025 1926 2025 1950 2025 1990 2025 1934 2025",R," ");
 for(q=1;q<=9;q+=2){a0=R[q];a1=R[q+1];
  for(w=0;w<2;w++){ # w=0 bond, w=1 bill
   nn=0;sx=0;sxx=0;gs=0;gb=0;
   for(yr=a0;yr<=a1;yr++){ if(cnt[yr]!=12)continue; if(w==1&&T_[yr]=="NA")continue;
     bb=(w==0)?B_[yr]:T_[yr]; x=(S_[yr]-1)-(bb-1); nn++;sx+=x;sxx+=x*x; gs+=log(S_[yr]);gb+=log(bb)}
   if(nn<5)continue; mu=sx/nn; sd=sqrt((sxx-nn*mu*mu)/(nn-1));
   geo=exp(gs/nn)-exp(gb/nn);
   printf "%s-%s over %s n=%d arith=%.2f%% se=%.2f%% geo(diff of geo means)=%.2f%% stockGeo=%.2f%% altGeo=%.2f%%\n",a0,a1,(w==0?"10y bond":"bills"),nn,mu*100,sd/sqrt(nn)*100,geo*100,(exp(gs/nn)-1)*100,(exp(gb/nn)-1)*100}}
}
