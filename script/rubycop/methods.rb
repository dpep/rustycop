# frozen_string_literal: true

# Ruby's answers to tests/rubycop/methods.rb, one per group of methods:
#
#   ruby script/rubycop/methods.rb < tests/rubycop/methods.rb > tests/rubycop/methods.txt

$stdin.read.split(/\n{2,}/).each do |methods|
  cop = Class.new { class_eval(methods) }
  puts cop.new.answer.inspect
end
