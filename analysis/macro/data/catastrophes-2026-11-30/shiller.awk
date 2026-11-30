# Monthly falls of the Shiller S&P composite (price = monthly average). Input: macro/shiller/shiller_monthly.csv of the data store (fa-data 0bdfc65).
# Prints the worst 1-month and 2-month changes and the months with a 1-month fall of 10%, 20% and 30% or more.
BEGIN{FS=","}
NR>1 && $2!=""{n++;p[n]=$2;m[n]=$1}
END{w1=0;w2=0; for(i=2;i<=n;i++){r=p[i]/p[i-1]-1; if(r<w1){w1=r;m1=m[i]}} for(i=3;i<=n;i++){r=p[i]/p[i-2]-1; if(r<w2){w2=r;m2=m[i]}}
 printf "worst 1 month %.1f%% (%s); worst 2 months %.1f%% (%s)\n",w1*100,m1,w2*100,m2
 split("10 20 30",U," "); for(k=1;k<=3;k++){t=-U[k]/100;cnt=0;s=""; for(i=2;i<=n;i++) if(p[i]/p[i-1]-1<=t){cnt++; s=s" "m[i]} printf "1 month <= -%s%%: %d months:%s\n",U[k],cnt,s}}
