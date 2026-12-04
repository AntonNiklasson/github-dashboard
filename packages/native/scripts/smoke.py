"""Exercise the actual native window in Xvfb; no Python dependencies required."""
import ctypes as c
import os
import subprocess
import re
import struct
import time
import zlib
from pathlib import Path
x = c.CDLL('libX11.so.6')
t = c.CDLL('libXtst.so.6')
x.XOpenDisplay.argtypes=[c.c_char_p]; x.XOpenDisplay.restype=c.c_void_p
x.XDefaultRootWindow.argtypes=[c.c_void_p]; x.XDefaultRootWindow.restype=c.c_ulong
x.XStringToKeysym.argtypes=[c.c_char_p]; x.XStringToKeysym.restype=c.c_ulong
x.XKeysymToKeycode.argtypes=[c.c_void_p,c.c_ulong]; x.XKeysymToKeycode.restype=c.c_uint
x.XFlush.argtypes=[c.c_void_p]
t.XTestFakeKeyEvent.argtypes=[c.c_void_p,c.c_uint,c.c_int,c.c_ulong]
t.XTestFakeMotionEvent.argtypes=[c.c_void_p,c.c_int,c.c_int,c.c_int,c.c_ulong]
t.XTestFakeButtonEvent.argtypes=[c.c_void_p,c.c_uint,c.c_int,c.c_ulong]
d=x.XOpenDisplay(None)
assert d, 'DISPLAY must point to a running X server'
root=x.XDefaultRootWindow(d)
for attempt in range(100):
    tree=subprocess.check_output(['xwininfo','-root','-tree'],text=True)
    match=re.search(r'(0x[0-9a-f]+) "GitHub Dashboard',tree)
    if match:
        window=int(match.group(1),16)
        info=subprocess.check_output(['xwininfo','-id',hex(window)],text=True)
        if 'IsViewable' in info:
            break
    time.sleep(.1)
else:
    raise AssertionError('Native window did not appear within 10 seconds')
x.XSetInputFocus.argtypes=[c.c_void_p,c.c_ulong,c.c_int,c.c_ulong]
x.XSetInputFocus(d,window,1,0)
x.XFlush(d)
class Image(c.Structure):
    _fields_=[('width',c.c_int),('height',c.c_int),('xoffset',c.c_int),('format',c.c_int),('data',c.c_void_p),('byte_order',c.c_int),('bitmap_unit',c.c_int),('bitmap_bit_order',c.c_int),('bitmap_pad',c.c_int),('depth',c.c_int),('bytes_per_line',c.c_int),('bits_per_pixel',c.c_int)]
x.XGetImage.argtypes=[c.c_void_p,c.c_ulong,c.c_int,c.c_int,c.c_uint,c.c_uint,c.c_ulong,c.c_int];x.XGetImage.restype=c.POINTER(Image)
x.XDestroyImage.argtypes=[c.POINTER(Image)]
def screenshot(name):
    image=x.XGetImage(d,root,0,0,1800,1100,0xffffffff,2)
    assert image
    im=image.contents
    data=c.string_at(im.data,im.bytes_per_line*im.height)
    assert im.bits_per_pixel==32
    rows=[]
    for y in range(im.height):
        row=data[y*im.bytes_per_line:y*im.bytes_per_line+im.width*4]
        rgb=bytearray(im.width*3)
        rgb[0::3]=row[2::4];rgb[1::3]=row[1::4];rgb[2::3]=row[0::4]
        rows.append(b'\0'+rgb)
    def chunk(tag,payload):return struct.pack('>I',len(payload))+tag+payload+struct.pack('>I',zlib.crc32(tag+payload)&0xffffffff)
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',im.width,im.height,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(b''.join(rows)))+chunk(b'IEND',b'')
    out=Path(__file__).resolve().parent.parent/'test-results';out.mkdir(exist_ok=True)
    (out/(name+'.png')).write_bytes(png)
    x.XDestroyImage(image)
    print(name, len(set(data)), 'distinct channel values')
    assert len(set(data))>50, 'Window did not render'
def key(name):
    code=x.XKeysymToKeycode(d,x.XStringToKeysym(name.encode()))
    t.XTestFakeKeyEvent(d,code,1,0);t.XTestFakeKeyEvent(d,code,0,0);x.XFlush(d);time.sleep(.4)
def click(px,py):
    t.XTestFakeMotionEvent(d,-1,px,py,0);t.XTestFakeButtonEvent(d,1,1,0);t.XTestFakeButtonEvent(d,1,0,0);x.XFlush(d);time.sleep(.4)
def title_contains(text):
    time.sleep(.3)
    title=subprocess.check_output(['xprop','-id',hex(window),'_NET_WM_NAME'],text=True)
    assert text in title, title

time.sleep(1)
for reset in ['Escape', 'h', 'h', 'k', 'k', 'k']:
    key(reset)
screenshot('board')
x.XResizeWindow.argtypes=[c.c_void_p,c.c_ulong,c.c_uint,c.c_uint]
x.XResizeWindow(d,window,420,800);x.XFlush(d);time.sleep(.6);screenshot('board-420')
x.XResizeWindow(d,window,1600,1000);x.XFlush(d);time.sleep(.6)
key('t');screenshot('board-light');key('t')
key('Return');title_contains('Overview');screenshot('overview')
key('2');title_contains('Comments');screenshot('comments')
key('3');title_contains('Files');screenshot('files')
key('Escape');key('j');key('Return');title_contains('Keep pending');screenshot('next-pr')
key('Escape');key('F1');screenshot('help')
key('Escape');key('r');screenshot('refreshed')
# Ask the application to close normally so eframe saves geometry/settings.
x.XInternAtom.argtypes=[c.c_void_p,c.c_char_p,c.c_int];x.XInternAtom.restype=c.c_ulong
class ClientMessage(c.Structure):
    _fields_=[('type',c.c_int),('serial',c.c_ulong),('send_event',c.c_int),('display',c.c_void_p),('window',c.c_ulong),('message_type',c.c_ulong),('format',c.c_int),('data',c.c_long*5)]
class Event(c.Union):
    _fields_=[('message',ClientMessage),('padding',c.c_long*24)]
event=Event();event.message.type=33;event.message.display=d;event.message.window=window;event.message.message_type=x.XInternAtom(d,b'WM_PROTOCOLS',0);event.message.format=32;event.message.data[0]=x.XInternAtom(d,b'WM_DELETE_WINDOW',0)
x.XSendEvent.argtypes=[c.c_void_p,c.c_ulong,c.c_int,c.c_long,c.POINTER(Event)]
x.XSendEvent(d,window,0,0,c.byref(event));x.XFlush(d)
time.sleep(.5)
tree=subprocess.check_output(['xwininfo','-root','-tree'],text=True)
assert '"GitHub Dashboard' not in tree, 'App did not close normally'
print('Normal shutdown verified')
