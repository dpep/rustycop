#---
shared_examples :a_b
shared_examples :'a b', :c
shared_examples :"it's_a"
shared_examples :"a\\b"
shared_examples :"a\nb"
shared_examples :é
shared_examples :a?
shared_examples :[]
shared_examples a, :b
shared_examples
RSpec.shared_context(:a) { }
RSpec.it_behaves_like :a
include_examples :a
foo.include_examples :a
self&.include_context :a
::RSpec.shared_examples_for :a
#--- {"config": {"EnforcedStyle": "symbol"}}
shared_examples 'a_b'
shared_examples 'A b  c', 'd'
shared_examples 'a!'
shared_examples 'a!?'
shared_examples 'a='
shared_examples '1a'
shared_examples ''
shared_examples '?'
shared_examples "É\n"
shared_examples "a\n"
shared_examples "a" 'b'
shared_examples "#{a}"
include_context "a'b"
