"""Counts the word forms in the Perseus texts.

CORPUS is a folder with clones of PerseusDL/canonical-greekLit and
PerseusDL/canonical-latinLit. Writes {greek,latin}.{train,test} in the current
folder. Texts in the test set (a fifth of the works) are not used to choose
stems, only to measure how well the choice does.
"""
import re,sys,glob,unicodedata,collections,hashlib,os
from multiprocessing import Pool
S=os.environ['CORPUS'].rstrip('/')+'/'
MAP=dict(zip('αβγδεζηθικλμνξοπρσςτυφχψω','abgdezhqiklmncoprsstufxyw'))
DIA={'\u0301':'/','\u0300':'\\','\u0342':'=','\u0313':')','\u0314':'(','\u0308':'+','\u0345':'|','\u0304':'_','\u0306':'^'}
ORD=')(+/\\=|_^'
def beta(w):
    w=unicodedata.normalize('NFD',w); out=[];i=0
    while i<len(w):
        c=w[i]; i+=1; d=''
        while i<len(w) and w[i] in DIA: d+=DIA[w[i]]; i+=1
        l=c.lower()
        if l not in MAP:
            if c in "'’ʼ᾽\u02bc\u1fbd": out.append("'"); continue
            return None
        d=''.join(sorted((x for x in d if x not in '_^'),key=ORD.index))
        if c!=l: 
            k=d.replace('|',''); out.append('*'+k+MAP[l]+('|' if '|' in d else ''))
        else: out.append(MAP[l]+d)
    return ''.join(out)
def text(f):
    t=open(f,encoding='utf8',errors='ignore').read()
    m=re.search(r'<body.*</body>',t,re.S) or re.search(r'<text.*</text>',t,re.S)
    t=m.group(0) if m else ''
    t=re.sub(r'<(note|speaker|head|bibl|del|label|foreign|orig|abbr)\b[^>]*(?<!/)>.*?</\1>',' ',t,flags=re.S)
    t=re.sub(r'<(lb|pb|cb|milestone)\b[^>]*break="no"[^>]*/>','',t)
    t=re.sub(r'-\s*(<(lb|pb)[^>]*>\s*)+','',t)
    t=re.sub(r'</?(hi|supplied|add|sic|corr|reg|persName|placeName|name|surname|w|c|unclear|expan|ex)\b[^>]*>','',t)
    t=re.sub(r'<[^>]+>',' ',t)
    import html
    return html.unescape(t)
GK=re.compile(r"[\u0370-\u03ff\u1f00-\u1fbc\u1fc1-\u1fff\u0300-\u0345]+['’ʼ᾽\u02bc\u1fbd]?"); LA=re.compile(r"[A-Za-zāēīōūăĕĭŏŭæœÆŒëïöü]+")
def one(a):
    k,f=a; c=collections.Counter()
    t=text(f)
    if k=='G':
        for w in GK.findall(unicodedata.normalize('NFC',t)):
            b=beta(w)
            if b and re.search('[a-z]',b): c[b]+=1
    else:
        t=unicodedata.normalize('NFD',t.replace('æ','ae').replace('œ','oe').replace('Æ','Ae').replace('Œ','Oe'))
        t=re.sub('[\u0300-\u036f]','',t)
        for w in LA.findall(t): c[w]+=1
    return f,c
if __name__=='__main__':
    for k,r in(('G','canonical-greekLit'),('L','canonical-latinLit')):
        fs=sorted(glob.glob(S+r+'/data/**/*.xml',recursive=True))
        by={}
        for f in fs: by.setdefault(os.path.dirname(f),[]).append(f)
        fs=[v[-1] for v in by.values()]   # one edition of each work
        tr,te=collections.Counter(),collections.Counter()
        with Pool(7) as p:
            for f,c in p.imap_unordered(one,[(k,f) for f in fs],4):
                h=int(hashlib.md5(os.path.relpath(os.path.dirname(f),S).encode()).hexdigest(),16)%5
                (te if h==0 else tr).update(c)
        for n,c in(('train',tr),('test',te)):
            open(f'{dict(G="greek",L="latin")[k]}.{n}','w').write(''.join(f'{w}\t{x}\n' for w,x in c.most_common()))
        print(k,len(fs),'works train',sum(tr.values()),len(tr),'test',sum(te.values()),len(te))
