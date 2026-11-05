"""Exercise source acquisition and rejection paths without network access."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT=Path(__file__).resolve().parents[3]/'scripts/fetch-sources.sh'
DATA=b'%PDF-1.4\napproved fixture bytes\n'


class SourceFetchTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        (self.root/'scripts').mkdir()
        (self.root/'docs/circuit/sources').mkdir(parents=True)
        shutil.copyfile(SCRIPT,self.root/'scripts/fetch-sources.sh')
        sha=hashlib.sha256(DATA).hexdigest()
        (self.root/'docs/circuit/sources/manifest.tsv').write_text('path\turl\tsha256\ttag\tnotes\nsheet.pdf\thttps://approved.test/sheet.pdf\t'+sha+'\tD\tApproved test source.\n')
        self.bin=self.root/'bin';self.bin.mkdir()
        for name in ['dirname','sha256sum','mktemp','mkdir','mv','rm']:
            (self.bin/name).symlink_to(shutil.which(name))
        self.payload=self.root/'payload';self.payload.write_bytes(DATA)
        self.capture=self.root/'curl-args.json'
        self.curl=self.bin/'curl'
        self.curl.write_text('#!'+sys.executable+'\nimport json,os,pathlib,sys\na=sys.argv[1:]\npathlib.Path(os.environ["CURL_ARGS_CAPTURE"]).write_text(json.dumps(a))\npathlib.Path(a[a.index("-o")+1]).write_bytes(pathlib.Path(os.environ["SOURCE_PAYLOAD"]).read_bytes())\n')
        self.curl.chmod(0o755)
        self.cache=self.root/'cache'
        self.env={**os.environ,'PATH':str(self.bin),'MS20_SOURCES':str(self.cache),'MS20_SOURCES_OFFLINE':'0','SOURCE_PAYLOAD':str(self.payload),'CURL_ARGS_CAPTURE':str(self.capture)}

    def run_fetch(self,offline=False):
        return subprocess.run(['/bin/bash',str(self.root/'scripts/fetch-sources.sh')],env={**self.env,'MS20_SOURCES_OFFLINE':str(int(offline))},capture_output=True,text=True)

    def test_missing_approved_source_uses_browser_user_agent_and_validates_hash(self):
        result=self.run_fetch()
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual((self.cache/'sheet.pdf').read_bytes(),DATA)
        args=json.loads(self.capture.read_text())
        self.assertEqual(args[args.index('--user-agent')+1],'Mozilla/5.0')
        self.assertIn('--fail',args)

    def test_downloaded_hash_mismatch_is_rejected_without_installing_it(self):
        self.payload.write_bytes(b'wrong source')
        self.assertNotEqual(self.run_fetch().returncode,0)
        self.assertFalse((self.cache/'sheet.pdf').exists())

    def test_corrupt_existing_cache_is_retained_and_never_redownloaded(self):
        self.cache.mkdir();(self.cache/'sheet.pdf').write_bytes(b'corrupt')
        self.assertNotEqual(self.run_fetch().returncode,0)
        self.assertEqual((self.cache/'sheet.pdf').read_bytes(),b'corrupt')
        self.assertFalse(self.capture.exists())

    def test_offline_missing_source_fails_without_network_call(self):
        self.assertNotEqual(self.run_fetch(offline=True).returncode,0)
        self.assertFalse(self.capture.exists())

    def test_valid_cache_is_verified_offline_without_network_call(self):
        self.cache.mkdir();(self.cache/'sheet.pdf').write_bytes(DATA)
        self.assertEqual(self.run_fetch(offline=True).returncode,0)
        self.assertFalse(self.capture.exists())

    def test_missing_curl_fails_even_with_an_offline_cache(self):
        self.curl.unlink()
        result=self.run_fetch(offline=True)
        self.assertNotEqual(result.returncode,0)
        self.assertIn('missing tool: curl',result.stderr)


if __name__=='__main__':unittest.main()
