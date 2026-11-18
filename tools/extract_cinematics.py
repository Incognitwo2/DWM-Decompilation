"""Original Starry Night sky: bank $02:$4F85, palette $17:$4712."""
from extract_graphics import offset, palette, tile_pixel
from rom_lz import decode_stream

def starry_sky(rom):
    vram=bytearray(8192)
    for bank,index,address in [(0x5b,0x1b,0x9000),(0x5b,0x1c,0x8800)]:
        data=decode_stream(rom,bank,index)
        vram[address-0x8000:address-0x8000+len(data)]=data
    vram[0xff0:0x1000]=b'\xff\x00'*8
    at=offset(2,0x720e)
    row=int.from_bytes(rom[at:at+2],'little');index=row;at+=2
    layout=bytearray([255]*1024)
    for _ in range(2048):
        value=rom[at];at+=1
        if value==0xd9:break
        if value==0xd8:
            row+=32;index=row
        else:
            if index>=len(layout):raise ValueError('Sky map exceeds VRAM')
            layout[index]=value;index+=1
    else:raise ValueError('Unterminated sky map')
    attrs=decode_stream(rom,0x3f,6)
    colors=palette(rom,0x69bd+3*64,32)
    pixels=bytearray()
    for y in range(256):
        for x in range(160):
            cell=y//8*32+x//8;flags=attrs[cell]
            xx=7-x%8 if flags&32 else x%8
            yy=7-y%8 if flags&64 else y%8
            tile=layout[cell]
            address=0x1000+(tile if tile<128 else tile-256)*16
            color=tile_pixel(vram,address//16,xx,yy)
            pixels.extend(colors[(flags&7)*4+color])
    return bytes(pixels)
