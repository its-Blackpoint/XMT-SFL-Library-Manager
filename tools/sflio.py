"""Swisson SWFL library reader/writer (reverse engineered, v1)."""
import struct, zlib
def read(path):
    d=open(path,'rb').read()
    H=struct.unpack_from('<4s15I',d,0)
    (magic,ver,hsz,fsz,crc,unk,nfix,nmode,o_mfr,o_fix,o_mode,o_ch,o_attr,o_rng,o_str,s_str)=H
    assert magic==b'SWFL' and fsz==len(d)
    assert zlib.crc32(d[:0x10]+b'\0'*4+d[0x14:])==crc
    s=lambda p: d[p:d.index(b'\0',p)].decode('utf-8')
    attrs=[d[o_attr+i*64:o_attr+i*64+64].split(b'\0')[0].decode() for i in range((o_ch-o_attr)//64)]
    lib=dict(source=d[0x40:0x60].split(b'\0')[0].decode(),date=d[0x60:0x80].split(b'\0')[0].decode(),unk=unk,attrs=attrs,mfrs=[])
    for i in range((o_fix-o_mfr)//56):
        p=o_mfr+i*56; nm=d[p:p+48].split(b'\0')[0].decode(); first,cnt=struct.unpack_from('<II',d,p+48)
        fxs=[]
        for f in range(first,first+cnt):
            q=o_fix+f*112; fn=d[q:q+96].split(b'\0')[0].decode()
            fm,mi,nmo,rm,rd,z=struct.unpack_from('<IHHHHI',d,q+96); assert mi==i and z==0
            ms=[]
            for m in range(fm,fm+nmo):
                np_,cp,fp,nc,ex=struct.unpack_from('<IIHHI',d,o_mode+m*16); assert fp==nc and ex&0xffff==0
                chs=[]
                for c in range(nc):
                    at,sb,rp=struct.unpack_from('<HHI',d,cp+c*8); rs=[]
                    if rp:
                        n=struct.unpack_from('<I',d,rp)[0]
                        for k in range(n):
                            a,b,fl,sp=struct.unpack_from('<BBHI',d,rp+4+k*8); rs.append((a,b,fl,s(sp)))
                    chs.append((attrs[at],sb,tuple(rs) if rp else None))
                ms.append(dict(name=s(np_),personality=ex>>16,channels=chs))
            fxs.append(dict(name=fn,rdm=(rm,rd),modes=ms))
        lib['mfrs'].append(dict(name=nm,fixtures=fxs))
    return lib

def write(lib,path):
    attrs=list(lib['attrs']); aidx={a:i for i,a in enumerate(attrs)}
    strs=bytearray(); sidx={}
    def S(t):
        if t not in sidx: sidx[t]=len(strs); strs.extend(t.encode()+b'\0')
        return sidx[t]
    fixtures=[(mi,f) for mi,m in enumerate(lib['mfrs']) for f in m['fixtures']]
    modes=[m for _,f in fixtures for m in f['modes']]
    nfix,nmode=len(fixtures),len(modes)
    o_mfr=0x80; o_fix=o_mfr+56*len(lib['mfrs']); o_mode=o_fix+112*nfix; o_attr=o_mode+16*nmode
    o_ch=o_attr+64*len(attrs)
    # channel lists (deduped) and range sets (deduped)
    chblob=[]; chidx={}; rsets=[]; ridx={}
    mode_ch=[]
    for m in modes:
        key=tuple(m['channels'])
        if key not in chidx:
            chidx[key]=len(chblob); chblob.extend(key)
        mode_ch.append(chidx[key])
    for (_,_,rs) in chblob:
        if rs is not None and rs not in ridx: ridx[rs]=sum(4+8*len(r) for r in rsets); rsets.append(rs)
    o_rng=o_ch+8*len(chblob); o_str=o_rng+sum(4+8*len(r) for r in rsets)
    for m in modes: S(m['name'])
    for rs in rsets:
        for r in rs: S(r[3])
    out=bytearray(o_str+len(strs))
    struct.pack_into('<4s15I',out,0,b'SWFL',1,0x80,len(out),0,len(lib['mfrs'])|(len(attrs)<<16),nfix,nmode,o_mfr,o_fix,o_mode,o_ch,o_attr,o_rng,o_str,len(strs))
    out[0x40:0x40+len(lib['source'])]=lib['source'].encode(); out[0x60:0x60+len(lib['date'])]=lib['date'].encode()
    fi=0
    for i,m in enumerate(lib['mfrs']):
        p=o_mfr+i*56; out[p:p+len(m['name'].encode())]=m['name'].encode(); struct.pack_into('<II',out,p+48,fi,len(m['fixtures'])); fi+=len(m['fixtures'])
    mi_=0
    for k,(mi,f) in enumerate(fixtures):
        q=o_fix+k*112; nb=f['name'].encode()[:95]; out[q:q+len(nb)]=nb
        struct.pack_into('<IHHHHI',out,q+96,mi_,mi,len(f['modes']),*f['rdm'],0); mi_+=len(f['modes'])
    for k,m in enumerate(modes):
        n=len(m['channels'])
        struct.pack_into('<IIHHI',out,o_mode+k*16,o_str+sidx[m['name']],o_ch+8*mode_ch[k],n,n,m['personality']<<16)
    for i,a in enumerate(attrs):
        out[o_attr+i*64:o_attr+i*64+len(a.encode())]=a.encode()
    for c,(a,sb,rs) in enumerate(chblob):
        struct.pack_into('<HHI',out,o_ch+8*c,aidx[a],sb,(o_rng+ridx[rs]) if rs is not None else 0)
    for rs in rsets:
        p=o_rng+ridx[rs]; struct.pack_into('<I',out,p,len(rs))
        for j,(a,b,fl,t) in enumerate(rs): struct.pack_into('<BBHI',out,p+4+8*j,a,b,fl,o_str+sidx[t])
    out[o_str:]=strs
    struct.pack_into('<I',out,0x10,zlib.crc32(out))
    open(path,'wb').write(out); return len(out)
