#---
é = STDOUT, ::STDERR, É::STDIN, STDIN::É, é::STDOUT, STDOUTS
$stdout = STDOUT
$stdout = ::STDOUT
$stderr = STDOUT
$stdout, $stderr = STDOUT, STDERR
$stdout ||= STDOUT
STDOUT = 1
STDERR.puts 'é'
"#{STDIN}é"
$stdin = (STDIN)
