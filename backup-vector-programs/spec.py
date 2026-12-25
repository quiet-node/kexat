import sys,re,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import a
t=open(sys.argv[1]).read()
ident=re.search(r'AGE-SECRET-KEY-PQ-1[0-9A-Z]+',t)[0]; rec=re.search(r'^ +(age1pq1[0-9a-z]+)$',t,re.M)[1]
d=[a.B.index(c) for c in ident.lower().split('1',1)[1]][:-6]
n=0
for x in d:n=n<<5|x
seed=(n>>(len(d)*5-256)).to_bytes(32,'big')
print('identity round trip',a.identity(seed)==ident,'recipient',a.recipient(seed)==rec)
