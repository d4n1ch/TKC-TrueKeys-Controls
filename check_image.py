"""Read the cached DLL as plain data. Does not load Windows modules."""
from pathlib import Path
import mmap, struct, re, sys
with Path(sys.argv[1]).open('rb') as src, mmap.mmap(src.fileno(),0,access=mmap.ACCESS_READ) as data:
    def word(o):
        return struct.unpack_from('<I',data,o)[0]
    nt=word(60)
    assert word(nt+8)==0x6AF783D4 and word(nt+24+56)==0x0B06D000
    base=struct.unpack_from('<Q',data,nt+48)[0]
    sec=nt+24+(word(nt+20)&65535)
    spans=[(word(a+12),word(a+16),word(a+20)) for a in range(sec,sec+40*(word(nt+6)&65535),40)]
    def offset(rva):
        return next(s+rva-b for b,l,s in spans if 0<=rva-b<l)
    def take(rva,length):
        start=offset(rva)
        return data[start:start+length]
    assert word(offset(0x619130c))==0x07CE1E61
    slots=[]
    for i in range(68):
        pair=offset(0x6791ab4+i*20)
        start=word(pair+16)
        assert 0x6793490<=start<=0x67948F8 and start%8==0
        at=start
        while int.from_bytes(take(at,8),'little'):
            entry=int.from_bytes(take(at,8),'little')
            assert entry>=2**63 or 0x06790000<=entry<0x067a0000
            slots.append(at)
            at+=8
    assert len(set(slots))==587 and slots[-1]==0x67948f8
    print('Supported title stamp, size, action entry and 587 import locations confirmed')
    text=Path("crates/runtime/src/glyphs.rs").read_text()
    constants={key:int(value,16) for key,value in re.findall(r'const (\w+): u32 = (0x[\dA-F_]+);',text)}
    sites=0
    for name in ('UI_FIND','ICON_LIST','ICON_RESOLVE','HINT_PRE_UPDATE','BUTTON_ICON','GAUGE_ICON','ACTION_ICONS','SNAP_GUN_GAUGES'):
        for loc in re.findall(r'const '+name+r'_(?:CALLS?|JUMP): [^=]+ = ([^;]+);',text):
            for value in re.findall(r'0x[0-9A-F_]+',loc):
                site=int(value,16)
                op,rel=struct.unpack('<Bi',take(site,5))
                assert op in (0xe8,0xe9) and site+5+rel==constants[name], (name,hex(site))
                sites+=1
    assert sites==12,sites
    assert int.from_bytes(take(constants['ICON_SOURCE_SLOT'],8),'little')==base+constants['ICON_SOURCE']
    print(f'{sites} prompt/UI branches and icon source verified')
    code=Path('crates/controls/src/ui.rs').read_text()
    known={key:int(value,16) for key,value in re.findall(r'const (\w+): usize = (0x[\dA-F_]+);',code)}
    prologues=re.findall(r'\(([A-Z_]+), \[(0x[0-9a-fx, ]+)\]\)',code)
    assert len(prologues)==19
    for name,expected in prologues:
        block=bytes(int(v,16) for v in expected.split(','))
        assert take(known[name],len(block))==block,name
    print('19 in-game menu renderer function signatures verified')
