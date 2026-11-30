# Counts of Table 3: input = date,close,low (the same series as cat2.awk). An episode starts when a qualifying day is more than 21 trading days after the previous qualifying day.
BEGIN{FS=","}
{n++;c[n]=$2}
END{split("5 7 10",T," "); for(k=1;k<=3;k++){t=-T[k]/100;cnt=0;ep=0;last=-100; for(i=2;i<=n;i++){if(c[i]/c[i-1]-1<=t){cnt++; if(i-last>21)ep++; last=i}} printf "1 day <= -%s%%: %d days, %d episodes\n",T[k],cnt,ep}
 split("10 20 30",U," "); for(k=1;k<=3;k++){t=-U[k]/100;cnt=0;ep=0;last=-100; for(i=22;i<=n;i++){if(c[i]/c[i-21]-1<=t){cnt++; if(i-last>21)ep++; last=i}} printf "21 days <= -%s%%: %d days, %d episodes\n",U[k],cnt,ep}}
