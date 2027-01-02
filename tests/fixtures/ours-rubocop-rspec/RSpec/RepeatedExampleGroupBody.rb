#---
describe('a') { b }
context('c') { b }
RSpec.describe('d') { b }; describe('e') { b }
describe { b }
describe { b }
describe('a', :d) { b }
describe('f', :d) { b }
describe(A) { b }
describe(A) { b }
describe(C) { b }
describe(C, :d) { b }
describe(a) { b }
describe('g') { }
describe('h') { }
describe('i') { skip }
describe('j') { skip }
describe('k') { _1 }
describe('l') { _1 }
describe('m') { |x| b }
