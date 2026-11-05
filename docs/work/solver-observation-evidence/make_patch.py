"""Generate an insertion-only observer diff; stripping marked blocks is exact."""
import difflib
import re
import unittest

import research

BEGIN = '\n/* MS20 OBSERVATION BEGIN */\n'
END = '/* MS20 OBSERVATION END */\n'


def log(kind, fields=(), condition='1'):
    fields = [('time', '%a', 'ckt->CKTtime'), ('delta', '%a', 'ckt->CKTdelta'),
              ('order', '%d', 'ckt->CKTorder'), ('mode', '%d', '(int)ckt->CKTmode'), *fields]
    fmt = 'MS20OBS kind=' + kind + ''.join(' ' + key + '=' + code for key, code, _ in fields)
    args = ', '.join(value for _, _, value in fields)
    return BEGIN + ('    if ((ckt->CKTmode & MODETRAN) && !(ckt->CKTmode & MODETRANOP) && (' +
        condition + ')) {\n        fprintf(stderr, "' + fmt + '\\n", ' + args + ');\n    }\n') + END


def generate():
    original, changed = {}, {}

    def add(path, anchor, observation, before=False, count=1):
        if path not in original:
            original[path] = (research.SOURCE / path).read_text()
            changed[path] = original[path]
        research.require(changed[path].count(anchor) == count, 'ambiguous anchor ' + path + ' ' + anchor[:60])
        changed[path] = changed[path].replace(anchor, observation + anchor if before else anchor + observation)

    tran = 'src/spicelib/analysis/dctran.c'
    add(tran, '    error = CKTaccept(ckt);', log('accepted', [('accepted', '%d', 'ckt->CKTstat->STATaccepted')]), before=True)
    add(tran, '        ckt->CKTtime += ckt->CKTdelta;', log('attempt-start'), before=True)
    add(tran, '        NIcomCof(ckt);', log('attempt-coefficients', [
        ('method', '%d', 'ckt->CKTintegrateMethod'), *[(f'a{i}', '%a', f'ckt->CKTag[{i}]') for i in range(7)],
        *[(f'h{i}', '%a', f'ckt->CKTdeltaOld[{i}]') for i in range(3)]]))
    add(tran, '        converged = NIiter(ckt,ckt->CKTtranMaxIter);', log('newton-return', [
        ('code', '%d', 'converged'), ('noncon', '%d', 'ckt->CKTnoncon'),
        ('device', '%s', 'ckt->CKTtroubleElt ? ckt->CKTtroubleElt->GENname : "none"'),
        ('node', '%d', 'ckt->CKTtroubleNode')]))
    add(tran, '        /* If no convergence in Central solver step */\n        if(converged != 0) {', log('reject-newton', [('code', '%d', 'converged')]))
    add(tran, '        past_breakpoint:', log('reject-breakpoint', [('breakpoint', '%a', 'g_mif_info.breakpoint.current')]))
    add(tran, '            error = CKTtrunc(ckt,&newdelta);', log('trunc-result', [('proposed', '%a', 'newdelta'), ('code', '%d', 'error')]))
    add(tran, '                /* not (newdelta > .9 * ckt->CKTdelta): reject the step',
        log('reject-truncation', [('proposed', '%a', 'newdelta')]), before=True)

    ni = 'src/maths/ni/niiter.c'
    add(ni, '        ckt->CKTnoncon = 0;', log('iteration-start', [('iteration', '%d', 'iterno + 1')]))
    add(ni, '            iterno++;', log('iteration-loaded', [('iteration', '%d', 'iterno'),
        ('noncon', '%d', 'ckt->CKTnoncon'), ('code', '%d', 'error')]))
    add(ni, '            if (iterno > maxIter) {', log('iteration-limit', [('iteration', '%d', 'iterno'), ('limit', '%d', 'maxIter')]))
    add(ni, '#ifdef STEPDEBUG\n            printf("noncon is %d\\n", ckt->CKTnoncon);',
        log('iteration-tested', [('iteration', '%d', 'iterno'), ('noncon', '%d', 'ckt->CKTnoncon')]), before=True)

    load = 'src/spicelib/analysis/cktload.c'
    add(load, '            error = DEVices[i]->DEVload (ckt->CKThead[i], ckt);', log('load-type', [
        ('type', '%s', 'DEVices[i]->DEVpublic.name'), ('noncon', '%d', 'ckt->CKTnoncon'),
        ('device', '%s', 'ckt->CKTtroubleElt ? ckt->CKTtroubleElt->GENname : "none"'),
        ('code', '%d', 'error')], 'ckt->CKTnoncon || error'))

    conv = 'src/maths/ni/niconv.c'
    add(conv, '        if (isnan(new)) {', log('node-nan', [('node', '%s', 'node->name')]))
    add(conv, '            if (fabs(new-old) >tol ) {', log('node-convergence', [
        ('node', '%s', 'node->name'), ('new', '%a', 'new'), ('old', '%a', 'old'), ('tol', '%a', 'tol')]), count=2)
    add('src/spicelib/analysis/cktop.c', '            int error = DEVices[i]->DEVconvTest (ckt->CKThead[i], ckt);',
        log('device-convergence-type', [('type', '%s', 'DEVices[i]->DEVpublic.name'),
        ('noncon', '%d', 'ckt->CKTnoncon'), ('code', '%d', 'error')], 'ckt->CKTnoncon || error'))

    jfet = 'src/spicelib/devices/jfet/jfetload.c'
    add(jfet, '                ichk1=1;', log('jfet-unlimited', [
        ('device', '%s', 'here->JFETname'), ('vgs', '%a', 'vgs'), ('vgd', '%a', 'vgd'),
        ('old-vgs', '%a', 'ckt->CKTstate0[here->JFETvgs]'),
        ('old-vgd', '%a', 'ckt->CKTstate0[here->JFETvgd]')]), before=True)
    add(jfet, '                vgs = DEVfetlim(vgs,*(ckt->CKTstate0 + here->JFETvgs),',
        log('jfet-after-pn-limit', [('device', '%s', 'here->JFETname'),
        ('vgs', '%a', 'vgs'), ('vgd', '%a', 'vgd'), ('limiter', '%d', 'icheck'),
        ('pn-limit-gd', '%d', 'ichk1')]), before=True)
    values = [('device', '%s', 'here->JFETname'), ('vgs', '%a', 'vgs'), ('vgd', '%a', 'vgd'),
        ('cg', '%a', 'cg'), ('cd', '%a', 'cd'), ('gm', '%a', 'gm'), ('gds', '%a', 'gds'),
        ('qgs', '%a', 'ckt->CKTstate0[here->JFETqgs]'), ('qgd', '%a', 'ckt->CKTstate0[here->JFETqgd]'),
        ('cqgs', '%a', 'ckt->CKTstate0[here->JFETcqgs]'), ('cqgd', '%a', 'ckt->CKTstate0[here->JFETcqgd]')]
    add(jfet, '            /*\n             *  check convergence \n             */',
        log('jfet-evaluated', [*values, ('limiter', '%d', 'icheck')]) + log('jfet-predictions', [
        ('device', '%s', 'here->JFETname'), ('pn-limit-gd', '%d', 'ichk1'),
        ('cghat', '%a', 'cghat'), ('cdhat', '%a', 'cdhat'), ('cg', '%a', 'cg'), ('cd', '%a', 'cd'),
        ('gate-tol', '%a', 'ckt->CKTreltol * MAX(fabs(cghat), fabs(cg)) + ckt->CKTabstol'),
        ('drain-tol', '%a', 'ckt->CKTreltol * MAX(fabs(cdhat), fabs(cd)) + ckt->CKTabstol')],
        '!(ckt->CKTmode & (MODEINITSMSIG | MODEINITTRAN | MODEINITJCT | MODEINITFIX))'), before=True)
    add(jfet, '                    ckt->CKTnoncon++;', log('jfet-flag', [
        ('device', '%s', 'here->JFETname'), ('noncon', '%d', 'ckt->CKTnoncon'), ('limiter', '%d', 'icheck')]), before=True)

    for path, prefix, fields, count in [
        ('bjt/bjtload.c', 'BJT', [('limiter', '%d', 'icheck'), ('vbe', '%a', 'vbe'), ('vbc', '%a', 'vbc')], 1),
        ('dio/dioload.c', 'DIO', [('limiter', '%d', 'Check_dio'), ('thermal-limit', '%d', 'Check_th'), ('vd', '%a', 'vd'), ('cd', '%a', 'cd')], 2),
        ('sw/swload.c', 'SW', [('previous', '%d', 'old_current_state'), ('current', '%d', 'current_state')], 1)]:
        full = 'src/spicelib/devices/' + path
        add(full, 'ckt->CKTnoncon++;', log(prefix.lower() + '-load-flag', [
            ('device', '%s', 'here->' + prefix + 'name'), ('noncon', '%d', 'ckt->CKTnoncon'), *fields]), before=True, count=count)

    for path, prefix, fields, count in [
        ('bjt/bjtconv.c', 'BJT', [('cchat', '%a', 'cchat'), ('cc', '%a', 'cc'), ('cbhat', '%a', 'cbhat'), ('cb', '%a', 'cb'), ('tol', '%a', 'tol')], 2),
        ('dio/dioconv.c', 'DIO', [('cdhat', '%a', 'cdhat'), ('cd', '%a', 'cd'), ('tol', '%a', 'tol')], 2),
        ('asrc/asrcconv.c', 'ASRC', [('previous', '%a', 'prev'), ('rhs', '%a', 'rhs'), ('diff', '%a', 'diff'), ('tol', '%a', 'tol')], 1)]:
        add('src/spicelib/devices/' + path, 'ckt->CKTnoncon++;', log(prefix.lower() + '-convergence-flag', [
            ('device', '%s', 'here->' + prefix + 'name'), ('noncon', '%d', 'ckt->CKTnoncon'), *fields]), before=True, count=count)

    add('src/spicelib/analysis/ckttrunc.c', '                error = DEVices[i]->DEVtrunc(ckt->CKThead[i], ckt, &timetemp);',
        log('trunc-type', [('type', '%s', 'DEVices[i]->DEVpublic.name'), ('proposed', '%a', 'timetemp'), ('code', '%d', 'error')]))
    add('src/spicelib/analysis/cktterr.c', '    *timeStep = MIN(*timeStep,del);', log('charge-truncation', [
        ('qcap', '%d', 'qcap'), ('proposed', '%a', 'del'), ('previous-limit', '%a', '*timeStep'),
        ('volttol', '%a', 'volttol'), ('chargetol', '%a', 'chargetol'), ('tol', '%a', 'tol'),
        ('difference', '%a', 'diff[0]'), ('factor', '%a', 'factor'),
        *[(f'q{i}', '%a', f'ckt->CKTstates[{i}][qcap]') for i in range(3)]]), before=True)
    for path, prefix, fields in [('cap/captrunc.c', 'CAP', ['qcap']),
        ('bjt/bjttrunc.c', 'BJT', ['qbe', 'qbc', 'qsub']),
        ('dio/diotrunc.c', 'DIO', ['capCharge']), ('jfet/jfettrun.c', 'JFET', ['qgs', 'qgd'])]:
        anchor = '            CKTterr(here->' + prefix + fields[0] + ',ckt,timeStep);'
        add('src/spicelib/devices/' + path, anchor, log('charge-map', [
            ('device', '%s', 'here->' + prefix + 'name'),
            *[(key, '%d', 'here->' + prefix + key) for key in fields]]), before=True)

    return original, changed


def strip(text):
    return re.sub(re.escape(BEGIN) + r'.*?' + re.escape(END), '', text, flags=re.S)


def validate(original, changed):
    research.require(strip(changed) == original, 'non-observation change')
    blocks = re.findall(re.escape(BEGIN) + r'(.*?)' + re.escape(END), changed, re.S)
    for block in blocks:
        # Added statements are only a read-only conditional and one fprintf.
        research.require(block.count('fprintf(stderr,') == 1 and block.count(';') == 1,
                         'observer contains other statements')
        research.require(not re.search(r'(\+\+|--|(?<![=!<>])=(?!=))',
            re.sub(r'"(?:[^"\\]|\\.)*"', '""', block)), 'observer writes state')
        code = re.sub(r'"(?:[^"\\]|\\.)*"', '""', block)
        calls = set(re.findall(r'\b(\w+)\s*\(', code))
        research.require(calls <= {'if', 'fprintf', 'fabs', 'MAX'}, 'observer calls other code')


def scope():
    original, changed = generate()
    for name, text in changed.items():
        validate(original[name], text)
    return original, changed


def patch():
    original, changed = scope()
    return ''.join(''.join(difflib.unified_diff(original[name].splitlines(True), text.splitlines(True),
        fromfile='a/' + name, tofile='b/' + name)) for name, text in changed.items())


class Tests(unittest.TestCase):
    def test_allowed_observation_only_scope_restores_every_original_byte(self):
        original, changed = scope()
        self.assertEqual(len(original), 18)
        for name, text in changed.items():
            self.assertEqual(strip(text), original[name])

    def test_committed_diff_is_exactly_the_reviewed_insertions(self):
        self.assertEqual((research.HERE / 'logging.patch').read_text(), patch())

    def test_solver_mutation_cannot_hide_in_observer_block(self):
        malicious = log('test').replace('fprintf(stderr,', 'ckt->CKTdelta = 1; fprintf(stderr,')
        with self.assertRaises(ValueError):
            validate('', malicious)
        with self.assertRaises(ValueError):
            validate('original', 'changed' + log('test'))
        with self.assertRaises(ValueError):
            validate('', log('test', condition='NIiter(ckt, 100)'))


if __name__ == '__main__':
    import sys
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    else:
        (research.HERE / 'logging.patch').write_text(patch())
