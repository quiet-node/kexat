"""Implementation A: Python only. Own ML-KEM-768 key generation (FIPS 203) and
X25519 (RFC 7748) on integers; hashes from CPython's built-in _sha2/_sha3."""
import sys
from _sha2 import sha256
from _sha3 import shake_128, shake_256, sha3_512
S='0123456789ABCDEFGHJKMNPQRSTVWXYZ'; B='qpzry9x8gf2tvdw0s3jn54khce6mua7l'
KEYS=['0'*26,'0'*25+'1','0123456789ABCDEFGHJKMNPQRS','Z'*26,'TVWXYZ0123456789ABCDEFGHJK']
def hm(k,m):
    k=k.ljust(64,b'\0'); assert len(k)==64
    return sha256(bytes(x^0x5c for x in k)+sha256(bytes(x^0x36 for x in k)+m).digest()).digest()
def hkdf(ikm,salt,info): return hm(hm(salt,ikm),info+b'\x01')
def rk(t):
    n=0
    for c in t: n=n*32+S.index(c)
    return n.to_bytes(17,'big')
Q=3329
def brv(i): return int(f'{i:07b}'[::-1],2)
Z=[pow(17,brv(i),Q) for i in range(128)]; G=[pow(17,2*brv(i)+1,Q) for i in range(128)]
def ntt(f):
    f=f[:];i=1;l=128
    while l>=2:
        for s in range(0,256,2*l):
            z=Z[i];i+=1
            for j in range(s,s+l):
                t=z*f[j+l]%Q; f[j+l]=(f[j]-t)%Q; f[j]=(f[j]+t)%Q
        l//=2
    return f
def mul(a,b):
    r=[]
    for i in range(128):
        a0,a1,b0,b1=a[2*i],a[2*i+1],b[2*i],b[2*i+1]
        r+=[(a0*b0+a1*b1*G[i])%Q,(a0*b1+a1*b0)%Q]
    return r
def sample(x):
    s=shake_128(x).digest(4096);r=[];i=0
    while len(r)<256:
        d1=s[i]+256*(s[i+1]%16); d2=s[i+1]//16+16*s[i+2]; i+=3
        if d1<Q:r.append(d1)
        if d2<Q and len(r)<256:r.append(d2)
    return r
def cbd(s,n):
    b=shake_256(s+bytes([n])).digest(128); v=int.from_bytes(b,'little')
    r=[]
    for i in range(256):
        w=v>>(4*i)&15; r.append(((w&1)+(w>>1&1)-(w>>2&1)-(w>>3&1))%Q)
    return r
def mlkem_pk(d):
    g=sha3_512(d+b'\x03').digest(); rho,sig=g[:32],g[32:]
    s=[ntt(cbd(sig,i)) for i in range(3)]; e=[ntt(cbd(sig,i+3)) for i in range(3)]
    out=b''
    for i in range(3):
        t=e[i]
        for j in range(3):
            t=[(x+y)%Q for x,y in zip(t,mul(sample(rho+bytes([j,i])),s[j]))]
        out+=sum(c<<(12*k) for k,c in enumerate(t)).to_bytes(384,'little')
    return out+rho
def x25519(k):
    P=2**255-19; n=int.from_bytes(k,'little'); n&=~7; n&=(1<<255)-1; n|=1<<254
    x2,z2,x3,z3,sw=1,0,9,1,0
    for t in range(254,-1,-1):
        b=n>>t&1
        if sw^b: x2,x3,z2,z3=x3,x2,z3,z2
        sw=b
        A=x2+z2;AA=A*A%P;Bb=x2-z2;BB=Bb*Bb%P;E=AA-BB;C=x3+z3;D=x3-z3;DA=D*A%P;CB=C*Bb%P
        x3=(DA+CB)**2%P;z3=9*(DA-CB)**2%P;x2=AA*BB%P;z2=E*(AA+121665*E)%P
    if sw:x2,z2=x3,z3
    return (x2*pow(z2,P-2,P)%P).to_bytes(32,'little')
def bech32(h,data):
    v=[];acc=bits=0
    for b in data:
        acc=acc<<8|b;bits+=8
        while bits>=5: bits-=5; v.append(acc>>bits&31)
        acc&=(1<<bits)-1
    if bits: v.append(acc<<(5-bits)&31)
    def pm(vs):
        c=1
        for x in vs:
            t=c>>25;c=(c&0x1ffffff)<<5^x
            for i,g in enumerate((0x3b6a57b2,0x26508e6d,0x1ea119fa,0x3d4233dd,0x2a1462b3)):
                if t>>i&1:c^=g
        return c
    p=pm([ord(c)>>5 for c in h]+[0]+[ord(c)&31 for c in h]+v+[0]*6)^1
    return h+'1'+''.join(B[x] for x in v+[p>>5*(5-i)&31 for i in range(6)])
def recipient(seed):
    x=shake_256(seed).digest(96)
    return bech32('age1pq'.split('1')[0]+'1pq',mlkem_pk(x[:32])+x25519(x[64:96]))
def identity(seed): return bech32('age-secret-key-pq-',seed).upper()
def main():
    t=hkdf(b'\x0b'*22,bytes(range(13)),bytes(range(0xf0,0xfa)))
    assert t.hex()=='3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf','RFC 5869 case 1'
    for k in KEYS:
        s=hkdf(rk(k),b'recovery-salt/v1',b'backup-age-identity/v1\0')
        assert s==hkdf(rk(k),b'recovery-salt/v1\0',b'backup-age-identity/v1\0')
        assert s!=hkdf(rk(k),b'recovery-salt/v1',b'backup-age-identity/v1')
        print(k,s.hex(),sha256(identity(s).encode()).hexdigest(),recipient(s),sep='\t')
if __name__=='__main__': main()
