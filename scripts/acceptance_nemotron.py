#!/usr/bin/env python3
"""Opt-in real Nemotron ASR + diarization acceptance, isolated from user projects."""
import argparse,json,os,signal,subprocess,time,wave
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument('--binary',type=Path,default=ROOT/'target/release/subsgen')
p.add_argument('--runtime',type=Path,required=True)
p.add_argument('--models',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--device',default='cpu')
a=p.parse_args();a.output.mkdir(parents=True,exist_ok=False)
(a.output/'models').symlink_to(a.models.resolve(),target_is_directory=True)
env=dict(os.environ,SUBSGEN_NEMO_WORKER=str(a.runtime.resolve()))
command=[str(a.binary.resolve()),'--data-dir',str(a.output.resolve())]
def run(*args,success=True,environment=env):
 r=subprocess.run(command+list(args),capture_output=True,text=True,env=environment,timeout=300)
 if success and r.returncode:raise RuntimeError(r.stderr)
 return r
def obj(*args,**kw):return json.loads(run(*args,**kw).stdout)
# Public JFK speech, repeated with a four-second silent gap, including lead/trail silence.
with wave.open(str(ROOT/'.local/jfk.wav')) as f: speech=f.readframes(f.getnframes());duration=f.getnframes()/f.getframerate()
wav=a.output/'speech-gaps.wav'
with wave.open(str(wav),'wb') as f:
 f.setparams((1,2,16000,0,'NONE','not compressed'));f.writeframes(bytes(3*32000)+speech+bytes(4*32000)+speech+bytes(3*32000))
video=a.output/'speech-gaps.mp4'
subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','color=c=black:s=320x180:r=10','-i',str(wav),'-shortest','-c:v','libx264','-c:a','aac',str(video)],check=True)
id=obj('import',str(video.resolve()),'--source','en','--targets','en')['project']['id']
args=['process',id,'--asr-model','nemotron-3-5','--diarize','--asr-device',a.device,'--threads','8']
start=time.monotonic();s=obj(*args);seconds=time.monotonic()-start
assert s['project']['source_language']=='en' and s['cues'] and s['speakers']
assert all(c['speaker_ids'] for c in s['cues'])
assert min(c['start_ms'] for c in s['cues'])>=2800
assert all(c['end_ms'] <= 3000+duration*1000+250 or c['start_ms'] >= 7000+duration*1000-250 for c in s['cues'])
assert s['speaker_analysis']['model_id']=='nemotron-3-diarization'
run('speaker-name',id,s['speakers'][0]['id'],'María — مريم')
cue=s['cues'][0]['id'];run('edit',id,cue,'--speakers','')
renamed=obj('show',id);assert renamed['speakers'][0]['label']=='María — مريم'
assert renamed['cues'][0]['speakers_edited'] and not renamed['cues'][0]['speaker_ids']
# With the executable deliberately unusable, completed checkpoints and saved turns must suffice.
unavailable=dict(env,SUBSGEN_NEMO_WORKER='/usr/bin/false')
resumed=obj(*args,environment=unavailable)
assert resumed['cues']==renamed['cues'] and resumed['speakers']==renamed['speakers']
run('undo',id);assert obj('show',id)['cues'][0]['speaker_ids']
run('redo',id);assert not obj('show',id)['cues'][0]['speaker_ids']
for extension in ['srt','ass']:run('export',id,str((a.output/('subtitles.'+extension)).resolve()))
# Explicit unsupported language is rejected before a job starts.
for language in ['he','auto']:
 unsupported=obj('import',str(video.resolve()),'--source',language)['project']['id']
 r=run('process',unsupported,'--asr-model','nemotron-3-5',success=False);assert r.returncode and 'language' in r.stderr
# Cancellation and retry use another project, without touching the user's projects.
second=obj('import',str(video.resolve()),'--source','en')['project']['id']
retry=['process',second,'--asr-model','nemotron-3-5','--asr-device',a.device,'--threads','8']
child=subprocess.Popen(command+retry,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
for line in child.stderr:
 if 'Nemotron 3.5' in line:break
time.sleep(.2);started=time.monotonic();child.send_signal(signal.SIGINT);child.communicate(timeout=8)
assert child.returncode!=0;latency=time.monotonic()-started
assert obj(*retry)['cues']
report=dict(passed=True,seconds=round(seconds,2),cues=len(s['cues']),speakers=len(s['speakers']),cancel_seconds=round(latency,2),device=a.device)
(a.output/'report.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
