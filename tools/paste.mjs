// What page/paste.js makes of a pasted text.   node tools/paste.mjs
import { createRequire } from 'node:module'; import assert from 'node:assert/strict'
const Paste = createRequire(import.meta.url)('../page/paste.js'), kind = t => Paste.read(t).kind
const ARG = `╷
│ Error: Unsupported argument
│ 
│   on network/nat.tf line 4, in resource "aws_eip" "nat":
│    4:   vpc = true
│ 
│ An argument named "vpc" is not expected here.
╵`
const cases = {
  'links, names, code, nothing'() {
    for (const t of ['github.com/a/b', 'https://github.com/a/b/tree/main/x', 'a/b', 'git.example.org/a/b', 'https://example.org']) assert.equal(kind(t), 'link', t)
    assert.equal(Paste.read('a/b').link, 'github.com/a/b'); assert.equal(Paste.read('git.example.org/b').link, 'git.example.org/b')
    assert.deepEqual(Paste.read(' aws_eip.vpc '), { kind: 'name', name: 'aws_eip' }); assert.equal(Paste.read('data.aws_region').name, 'data.aws_region')
    for (const t of ['resource "aws_eip" "a" {\n  vpc = true\n}', 'locals { a = 1 }', '{"resource":{}}']) assert.equal(kind(t), 'code', t)
    assert.equal(kind(' \n '), 'empty'); assert.equal(kind('hello there'), 'other')
    assert.equal(Paste.read('```hcl\nlocals {}\n```').text, 'locals {}')
  },
  'an argument, with the frame of the terminal, with colours, in a build log'() {
    const want = { kind: 'argument', file: 'network/nat.tf', line: 4, code: '  vpc = true', in: 'resource', type: 'aws_eip', label: 'nat', name: 'vpc' }
    assert.deepEqual(Paste.read(ARG).errors, [want])
    assert.deepEqual(Paste.read(ARG.replace('Error:', '\x1b[31mError:\x1b[0m')).errors, [want])
    assert.deepEqual(Paste.read(ARG.split('\n').map(l => '2026-12-28T10:00:00.1234567Z ' + l).join('\r\n')).errors, [want])
    assert.deepEqual(Paste.read(ARG + '\n' + ARG).errors, [want]) // twice the same is one
    assert.equal(Paste.piece([want], 'vpc').text, 'resource "aws_eip" "nat" {\n  vpc = true\n}\n'); assert.deepEqual([...Paste.piece([want], 'vpc').lines], [[2, 0]])
  },
  'text out of a chat: round quotes, no-break spaces'() {
    assert.equal(Paste.read('resource “aws_eip” “a” {\n\u00a0 vpc = true\n}').text, 'resource "aws_eip" "a" {\n  vpc = true\n}')
    const own = 'resource "aws_x" "a" {\n  description = "the “old” one"\n}'; assert.equal(Paste.read(own).text, own) // quotes inside a value stay
    assert.equal(Paste.read('An argument named “vpc” is not expected here.').errors[0].name, 'vpc')
  },
  'one line without its block'() { assert.deepEqual(Paste.read('vpc = true').errors, [{ kind: 'argument', file: '', line: 0, code: 'vpc = true', in: '', type: '', label: 'x', name: 'vpc' }]) },
  'only the last sentence'() { const [e] = Paste.read('An argument named "vpc" is not expected here.').errors; assert.equal(e.name, 'vpc'); assert.equal(e.type, '') },
  'code that speaks about a message in a comment stays code'() { assert.equal(kind('# An argument named "vpc" is not expected here.\nresource "aws_eip" "a" {\n  vpc = true\n}'), 'code') },
  'a block, a line that goes on, a name deeper inside'() {
    const [e] = Paste.read('Error: Unsupported block type\n\n  on a.tf line 3, in resource "aws_x" "y":\n   3:   old_block {\n\nBlocks of type "old_block" are not expected here.').errors
    assert.equal(Paste.piece([e], 'old_block').text, 'resource "aws_x" "y" {\n  old_block {}\n}\n')
    const [f] = Paste.read('Error: Unsupported argument\n\n  on a.tf line 3, in resource "aws_x" "y":\n   3:   groups = [\n\nAn argument named "groups" is not expected here.').errors
    assert.equal(Paste.piece([f], 'net.groups').text, 'resource "aws_x" "y" {\nnet {\n  groups = null\n}\n}\n'); assert.deepEqual([...Paste.piece([f], 'net.groups').lines], [[3, 0]])
  },
  'something that is read'() {
    const say = (code, name) => Paste.read(`Error: Unsupported attribute\n\n  on a.tf line 9, in output "x":\n   9: ${code}\n\nThis object has no argument, nested block, or exported attribute named\n"${name}".`).errors[0]
    const e = say('  value = data.aws_region.current.name', 'name'); assert.deepEqual([e.in, e.type, e.label, e.name], ['data', 'aws_region', 'current', 'name'])
    assert.equal(Paste.piece([e], 'name').text, 'data "aws_region" "current" {\n}\nlocals {\n  value = data.aws_region.current.name\n}\n')
    const i = say('    "arn:${aws_eip.nat[0].vpc}",', 'vpc'); assert.equal(Paste.piece([i], 'vpc').text, 'resource "aws_eip" "nat" {\n  count = 1\n}\nlocals {\n  value = aws_eip.nat[0].vpc\n}\n')
    assert.equal(say('  value = module.net.old', 'old').type, '')
  },
  'a type, a warning, something missing'() {
    const [t] = Paste.read('Error: Invalid resource type\n\n  on a.tf line 1, in resource "aws_opsworks_stack" "s":\n   1: resource "aws_opsworks_stack" "s" {\n\nThe provider hashicorp/aws does not support resource type\n"aws_opsworks_stack".').errors
    assert.deepEqual([t.kind, t.type, t.name], ['type', 'aws_opsworks_stack', '']); assert.equal(Paste.piece([t], '').text, 'resource "aws_opsworks_stack" "s" {}\n')
    const [w] = Paste.read('Warning: Argument is deprecated\n\n  with aws_s3_bucket.logs,\n  on s.tf line 15, in resource "aws_s3_bucket" "logs":\n  15:   acl    = "log-delivery-write"\n\nUse the aws_s3_bucket_acl resource instead').errors; assert.deepEqual([w.kind, w.type, w.name], ['argument', 'aws_s3_bucket', 'acl'])
    const [m] = Paste.read('Error: Missing required argument\n\n  on a.tf line 1, in resource "aws_eip" "s":\n   1: resource "aws_eip" "s" {\n\nThe argument "domain" is required, but no definition was found.').errors; assert.deepEqual([m.kind, m.type, m.name], ['required', 'aws_eip', 'domain'])
  },
}
let bad = 0; for (const [n, f] of Object.entries(cases)) try { f(); console.log('ok  ', n) } catch (e) { bad++; console.log('BAD ', n, '\n', e.message) } process.exit(bad ? 1 : 0)
