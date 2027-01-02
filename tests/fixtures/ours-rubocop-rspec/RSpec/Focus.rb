#---
::RSpec.fdescribe 'a' do
  focus 'without a regular name' do
  end
  fit('b', :focus) { }
  Foo.fit 'c'
  RSpec&.fit 'd'
  RSpec::Core.fdescribe 'e'
end
#--- {"why": "where the metadata stands"}
it 'a', :focus, :slow, focus: true do
end
it :focus
it 'b', { focus: true, slow: true }, &block
it 'c', slow: true,
        focus: true
it 'd', 'focus' => true, focus: false
it 'e', **options, focus: true
it 'f' , :focus
it 'g', slow: true, :focus => true, focus: true
it('h', # why
   :focus)
#---
shared_examples 'a', :focus do
  fit.foo
  it('b', :focus).foo
  foo(fit)
  foo.bar(it('c', focus: true))
  def self.a
    fit 'd'
  end
  define_method(:b) { fit 'e' }
end
def b = fit
#---
it_behaves_like 'a', :focus
include_context 'b', focus: true
before(:focus) { fit }
pending 'c', :focus
fit { _1 }
xit(:focus) { it }
