# Part of pack.py: the movies PlayMovie asks for. Their pictures stay in
# Cinepak, what RPG Maker's games have them in and what src/movie.c reads; any
# other is made it. movieNN.bin: "MOV1", the width and the height, how many
# pictures, a thousandth of a second each; where each one is; and the pictures.
def one_movie(name,n):
    p=next((q for d in GAMES+MORE for q in [d+'Movie/'+f for f in (os.listdir(d+'Movie') if os.path.isdir(d+'Movie') else ())] if os.path.splitext(os.path.basename(q))[0].lower()==os.path.splitext(name)[0]),None)
    if not p: warn('no movie %s'%name); return
    probe=lambda f,*a: json.loads(subprocess.run(['ffprobe','-v','error','-of','json',*a,f],check=True,capture_output=True,text=True).stdout)
    v=next(s for s in probe(p,'-show_streams')['streams'] if s['codec_type']=='video'); q=p
    if v['codec_name']!='cinepak' or v['width']>320 or v['height']>240 or v['width']%4 or v['height']%4:
        q=WORK+'movie%02d.avi'%n; subprocess.run(['ffmpeg','-v','error','-y','-i',p,'-an','-vf','scale=320:240:force_original_aspect_ratio=decrease:force_divisible_by=4','-c:v','cinepak',q],check=True)
    v=next(s for s in probe(q,'-show_streams')['streams'] if s['codec_type']=='video'); a,b=map(int,v['r_frame_rate'].split('/')); raw=open(q,'rb').read(); at=[]; body=bytearray()
    for k in probe(q,'-select_streams','v','-show_packets')['packets']:
        o,z=int(k['pos']),int(k['size']); d=raw[o+8:o+8+z] if raw[o+4:o+8]==struct.pack('<I',z) else raw[o:o+z]; at.append((len(body),len(d))); body+=d+bytes(-len(d)%8)
    head=16+8*len(at); head+=-head%8; ahead=(struct.pack('>4sHHII',b'MOV1',v['width'],v['height'],len(at),round(1e6*b/a))+b''.join(struct.pack('>II',head+o,z) for o,z in at)).ljust(head,b'\0'); open(OUT+'movie%02d.bin'%n,'wb').write(ahead+body)
    if any(s['codec_type']=='audio' for s in probe(p,'-show_streams')['streams']): RECORDED.append((p,'movie%02d'%n,True))
for name,n in MOVIES.items(): one_movie(name,n)
