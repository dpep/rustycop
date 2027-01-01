# frozen_string_literal: true

# Ruby's answers to tests/rubycop/expressions.rb, one per line:
#
#   ruby script/rubycop/expressions.rb < tests/rubycop/expressions.rb > tests/rubycop/expressions.txt

$stdin.each_line { |line| puts eval(line, Object.new.instance_eval { binding }).inspect }
