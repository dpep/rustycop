#---
it 'a' do
  expect(b)
  expect b
  expect { c }
  expect {}
  expect { |x| c }
  expect { _1 }
  expect do c end
  expect(b) { c }
  expect(b).to d
  e.expect(b)
  e&.expect(b)
  f(expect(b))
  begin expect(g) end
  begin; expect(g); h; end
  (expect(g))
  h { expect(g) }
  h { expect { g } }
  h { _1; expect(g) }
  i if expect(g)
end
it('j') { expect(b) }
it('j') { expect }
it('k') { expect { expect } }
it('k') { expect { expect(b) } }
it('l') { _1; expect(b) }
foo { expect(b); c }
