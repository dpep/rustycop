#---
describe('a') { b }
context('a') { c }
RSpec.describe('a') { b }; describe('a') { b }
describe('a', :d) { b }
describe('a', :d) { b }
describe { b }
describe { b }
describe('a') { skip }
describe('a') { skip 'e'; b }
describe('a') { pending { } }
xdescribe('a') { b }
describe('e') { _1 }
describe('f') { _1 }
describe { it }
describe(A) { }
describe(A) { }
foo.describe('a') { b }
shared_examples('a') { b }
foo { describe('g') { }; describe('h') { }; describe('g') { } }
foo { describe('i') { }; foo }
skip('a') { }
