# Records the type Psych gives each scalar: ruby tests/config/scalars.rb > tests/config/scalars.tsv
require 'yaml'
%w[yes Yes YES y n on off No true TRUE false ~ null Null nullx 1 -1 +1 010 08 0x1F 0b101 1_000 1,000 1e3 1.5e3 1.5e+3
   1. .5 . -.5 1.2.3 2.7 3 .inf -.inf .NaN :foo :"a\ b" :'x' ::x : 12:30 12:30:45 1:2.5 -12:30 2020-01-01 2020-13-01
   2020-01-01T10:00:00Z 1a a1 -a - é $x "1" '1' 1_ _1 0 00 0o7 +0x1f 1__0 123456789012 off5 onn ok
   !ruby/regexp\ /a.b/i !ruby/symbol\ foo !str\ 1 !!str\ 2 !!int\ 3 !!float\ 4 !foo\ 5 a:b =x <x 1.0 100.0 1.50
   10.25].each do |text|
  value = begin
    YAML.safe_load("a: #{text}\n", permitted_classes: [Regexp, Symbol], aliases: true)['a'].inspect
  rescue StandardError
    'error'
  end
  puts "#{text}\t#{value}"
end
