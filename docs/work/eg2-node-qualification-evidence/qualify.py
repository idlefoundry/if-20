"""One approved stock OP/AC invocation, using only retained frozen biases."""
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import re
import resource
import struct
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CACHE = Path.home()/'.cache/ms20-eg2-node-qualification'
OLD = Path.home()/'.cache/ms20-joined-startup/one-diagnostic'
TIME = 578.046439194340e-6
PARAMETERS = ('gm','gds','gmbs','vgs','vds','vbs','von','cgs','cgd','cgb','cbd','cbs')
BIASES = {'vp':'vp','decay_gate':'eg2_decay_gate','decay_source':'eg2_decay_source',
          'shared':'eg2_shared','hold_logic':'eg2_hold_logic','release_sink':'eg2_release_sink',
          'attack_gate':'eg2_attack_gate','attack_terminal':'eg2_attack_terminal','env':'eg2_env',
          'x_dut.g1':'x_eg2_ic22.g1','x_dut.g2':'x_eg2_ic22.g2','x_dut.g3':'x_eg2_ic22.g3'}


def require(ok,message):
    if not ok: raise ValueError(message)


def save(path,value):
    path.write_text(json.dumps(value,indent=2,allow_nan=False)+'\n')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_raw(path):
    data=path.read_bytes(); marker=b'Binary:\n'; split=data.find(marker)
    require(split>=0,'missing binary raw header')
    header=data[:split].decode(); body=data[split+len(marker):]
    match=re.search(r'No\. Variables:\s*(\d+)',header)
    points=re.search(r'No\. Points:\s*(\d+)',header)
    require(match is not None and points is not None,'missing raw dimensions')
    width,count=int(match[1]),int(points[1])
    require(width>0 and count==1,'expected exactly one OP or AC point')
    require('Variables:\n' in header,'missing raw variables')
    names=[line.split()[1].lower() for line in header.split('Variables:\n')[1].splitlines() if line.strip()]
    names=[n[2:-1] if re.fullmatch(r'[vi]\(@.+\)',n) else n for n in names]
    require(len(names)==width and len(set(names))==width,'wrong or duplicate variable inventory')
    complex_data='Flags: complex' in header
    require(complex_data or 'Flags: real' in header,'unsupported raw flags')
    floats=width*(2 if complex_data else 1)
    require(len(body)==floats*8,'short or extra raw data')
    values=struct.unpack('<'+str(floats)+'d',body)
    require(all(math.isfinite(v) for v in values),'nonfinite raw data')
    values=[complex(values[i],values[i+1]) for i in range(0,len(values),2)] if complex_data else [complex(v,0) for v in values]
    return dict(zip(names,values)),complex_data


def verify_bias(plot,bias):
    for node,expected in bias.items():
        require(math.isfinite(expected) and 'v('+node+')' in plot,'missing or invalid frozen bias')
        value=plot['v('+node+')']
        require(abs(value.real-expected)<=1e-9 and value.imag==0,'frozen bias mismatch: '+node)


def card(text):
    models='\n'.join(line for line in text.splitlines() if line.startswith('.model CD4007_'))+'\n'
    require(len(models.splitlines())==4,'wrong card model inventory')
    start=text.index('.subckt CD4007 '); end=text.index('.ends CD4007',start)+len('.ends CD4007')
    return models+text[start:end]+'\n'


def prepare():
    spec=importlib.util.spec_from_file_location('retained',REPO/'docs/work/joined-startup-evidence/audit.py')
    audit=importlib.util.module_from_spec(spec);spec.loader.exec_module(audit)
    provenance=json.loads((REPO/'docs/work/joined-startup-evidence/diagnostic.json').read_text())
    for name,expected in provenance['sha256'].items(): require(digest(OLD/name)==expected,'changed retained '+name)
    summary,names,rows=audit.raw(OLD/'plot0.raw',keep_all=True)
    row=min(rows,key=lambda r:abs(r[0]-TIME)); require(abs(row[0]-TIME)<1e-15,'recorded bias time missing')
    state=dict(zip(names,row)); bias={node:state['v('+source+')'] for node,source in BIASES.items()}
    original=card((OLD/'circuit.cir').read_text())
    body='EG2 shared-node frozen-bias qualification, not a reference\n.temp 25\n.options method=gear maxord=2 reltol=1e-4 trtol=1\n'+original
    body+='X_dut vp vp decay_gate decay_source shared hold_logic 0 release_sink shared attack_gate attack_terminal env vp vp CD4007\n'
    for i,(node,value) in enumerate(bias.items()):
        body+=f'Vport {node} 0 DC {value:.17e} AC 1\n' if node=='shared' else f'Vbias{i} {node} 0 DC {value:.17e} AC 0\n'
    asks=[f'@m.x_dut.mn{n}[{p}]' for n in [2,3] for p in PARAMETERS]
    body+='.save all i(vport) '+' '.join(asks)+'\n'
    body+='.control\nset filetype=binary\nset noaskquit\nop\nwrite op.raw all\nac lin 1 1MEG 1MEG\nwrite ac.raw all\nrusage all\nquit\n.endc\n.end\n'
    require(body.count('\nop\n')==1 and body.count('\nac lin ')==1 and '\ntran ' not in body,'unbriefed analysis')
    require(card(body)==original,'changed model card')
    CACHE.mkdir()  # Exclusive creation prevents reuse or retry of this qualification.
    (CACHE/'circuit.cir').write_text(body)
    fixture={'machine':'lab-linux','source_raw_sha256':provenance['sha256']['plot0.raw'],
             'source_time_seconds':row[0],'source_points':summary['points'],'source_width':summary['variables'],
             'bias_volts':bias,'card_sha256':hashlib.sha256(original.encode()).hexdigest(),
             'executable_deck_sha256':digest(CACHE/'circuit.cir'),
             'test_port':'shared, pins 5 and 9 together','frequency_hz':1e6,
             'fixture_conditions':'Every package channel voltage and internal gate voltage is independently frozen. Ideal sources absorb the original history-dependent gate currents; this is a local card measurement, not a new trajectory.',
             'admittance_sign':'Y = -I(Vport) / V(shared), positive current enters the DUT.'}
    save(ROOT/'fixture.json',fixture)
    return fixture


def execute():
    version=subprocess.run([str(REPO/'scripts/ngspice.sh'),'--version'],capture_output=True,text=True,check=True)
    require('ngspice-47' in version.stdout+version.stderr,'stock ngspice 47 missing')
    require(not CACHE.exists(),'qualification already prepared or consumed')
    fixture=prepare()
    save(CACHE/'allowance.json',{'invocations':1,'scope':'one stock OP and 1 MHz AC, no retry','status':'consumed'})
    cmd=[str(REPO/'scripts/ngspice.sh'),'-b','-o','ngspice.log','circuit.cir']
    before=resource.getrusage(resource.RUSAGE_CHILDREN); start=time.monotonic()
    result=subprocess.run(cmd,cwd=CACHE,capture_output=True,text=True)
    after=resource.getrusage(resource.RUSAGE_CHILDREN)
    (CACHE/'console.log').write_text(result.stdout+result.stderr)
    record={'command':cmd,'returncode':result.returncode,'machine':'lab-linux','tool':version.stdout+version.stderr,
            'wall_seconds':time.monotonic()-start,'child_cpu_seconds':after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime,
            'status':'unvalidated','sha256':{p.name:digest(p) for p in CACHE.iterdir() if p.is_file()}}
    save(ROOT/'run.json',record)
    log=(CACHE/'ngspice.log').read_text()
    require(result.returncode==0 and not re.search(r'error:|timestep too small|singular matrix|doanalyses:|\bnan\b',log,re.I),'ngspice qualification failed')
    op,complex_op=read_raw(CACHE/'op.raw'); ac,complex_ac=read_raw(CACHE/'ac.raw')
    require(not complex_op and complex_ac,'OP/AC plot types incorrect')
    verify_bias(op,fixture['bias_volts'])
    require(ac.get('frequency')==complex(1e6,0) and abs(ac.get('v(shared)',0)-1)<1e-12,'missing or wrong AC stimulus')
    require('i(vport)' in ac,'missing test-port current')
    y=-ac['i(vport)']/ac['v(shared)']; ceq=y.imag/(2*math.pi*1e6)
    channels={}
    for n in [2,3]:
        channels['mn'+str(n)]={}
        for p in PARAMETERS:
            key=f'@m.x_dut.mn{n}[{p}]'
            require(key in op and key in ac,'missing device field '+key)
            channels['mn'+str(n)][p]={'op':op[key].real,'ac_real':ac[key].real,'ac_imag':ac[key].imag}
    analysis={'validated_reference':False,'hypothesis':'Weak shared-node termination in the unchanged current card',
              'conductance_siemens':y.real,'susceptance_siemens':y.imag,'signed_equivalent_capacitance_farads':ceq,
              'falsification_bounds':{'conductance_siemens':1e-9,'capacitance_farads':0.1e-12},
              'hypothesis_falsified':abs(y.real)>1e-9 or abs(ceq)>0.1e-12,'channels':channels,
              'limitation':'Local frozen-bias AC, not the full transient Jacobian or a real-device capacitance measurement. It cannot establish a model correction or reference pass.'}
    record['status']='completed frozen-bias qualification; no reference acceptance'
    save(ROOT/'run.json',record);save(ROOT/'measurement.json',analysis)
    print(json.dumps({k:v for k,v in analysis.items() if k!='channels'},indent=2))


class QualificationTests(unittest.TestCase):
    def test_frozen_bias_verification_rejects_missing_nonfinite_or_changed_bias(self):
        verify_bias({'v(a)':complex(2,0)},{'a':2.})
        for plot,bias in [({}, {'a':2.}),({'v(a)':complex(3,0)},{'a':2.}),({'v(a)':complex(float('nan'),0)},{'a':2.}),({'v(a)':complex(2,0)},{'a':float('inf')})]:
            with self.assertRaises(ValueError): verify_bias(plot,bias)

    def test_retained_fixture_preserves_card_and_only_one_op_and_ac_analysis(self):
        original=card((OLD/'circuit.cir').read_text())
        fixture=(CACHE/'circuit.cir').read_text()
        self.assertEqual(card(fixture),original)
        self.assertEqual(fixture.count('\nop\n'),1)
        self.assertEqual(fixture.count('\nac lin 1 1MEG 1MEG\n'),1)
        self.assertNotIn('\ntran ',fixture)
        self.assertEqual(fixture.count('Vport shared 0 DC '),1)
        self.assertIn('shared hold_logic 0 release_sink shared attack_gate',fixture)
        top=fixture.replace(original,'',1).split('.control')[0].splitlines()[1:]
        self.assertTrue(all(not line or line.startswith('.') or line[0] in 'VX' for line in top))
        op,_=read_raw(CACHE/'op.raw')
        verify_bias(op,json.loads((ROOT/'fixture.json').read_text())['bias_volts'])

    def test_consumed_allowance_and_missing_or_wrong_tool_prevent_another_run(self):
        from unittest import mock
        import tempfile
        with tempfile.TemporaryDirectory() as temp:
            cache=Path(temp)/'one-case';cache.mkdir()
            correct=subprocess.CompletedProcess([],0,stdout='ngspice-47',stderr='')
            with mock.patch(__name__+'.CACHE',cache), mock.patch('subprocess.run',return_value=correct) as run:
                with self.assertRaises(ValueError): execute()
                self.assertEqual(run.call_count,1)  # Version query only; never a second analysis.
            cache=Path(temp)/'absent'
            for response in [subprocess.CompletedProcess([],0,stdout='ngspice-46',stderr=''),None]:
                with mock.patch(__name__+'.CACHE',cache):
                    kwargs={'return_value':response} if response else {'side_effect':FileNotFoundError('missing tool')}
                    with mock.patch('subprocess.run',**kwargs):
                        with self.assertRaises((ValueError,FileNotFoundError)): execute()
                    self.assertFalse(cache.exists())

    def test_stock_raw_parser_rejects_short_nonfinite_and_duplicate_data(self):
        import tempfile
        header=b'Flags: real\nNo. Variables: 1\nNo. Points: 1\nVariables:\n0 v(a) voltage\nBinary:\n'
        with tempfile.TemporaryDirectory() as temp:
            path=Path(temp)/'op.raw';path.write_bytes(header+struct.pack('<d',2.))
            self.assertEqual(read_raw(path)[0]['v(a)'],complex(2,0))
            for data in [header,header+struct.pack('<d',float('nan')),header+struct.pack('<d',float('inf')),header+struct.pack('<dd',2.,3.),header.replace(b'Variables: 1',b'Variables: 2').replace(b'Binary:',b'1 v(a) voltage\nBinary:')+struct.pack('<dd',2.,3.)]:
                path.write_bytes(data)
                with self.assertRaises(ValueError): read_raw(path)
            complex_header=header.replace(b'Flags: real',b'Flags: complex')
            path.write_bytes(complex_header+struct.pack('<dd',2.,3.))
            self.assertEqual(read_raw(path),({'v(a)':complex(2,3)},True))


if __name__=='__main__':
    if sys.argv[1:]==['test']: unittest.main(argv=[sys.argv[0]])
    elif sys.argv[1:]==['run']: execute()
    else: raise SystemExit('usage: qualify.py test|run')
