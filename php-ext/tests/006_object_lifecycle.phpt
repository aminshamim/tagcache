--TEST--
TagCache objects close their connections when destroyed and cannot be cloned
--SKIPIF--
<?php
if (!extension_loaded('tagcache')) echo 'skip';
$fp = @fsockopen('127.0.0.1', 1984, $e, $s, 0.2);
if (!$fp) { echo 'skip'; }
?>
--FILE--
<?php
$fds = fn() => count(scandir('/dev/fd'));
$before = $fds();
for ($i = 0; $i < 50; $i++) { $t = TagCache::create(['pool_size' => 2]); $t->set('phpt_life', 'v', ['phpt']); unset($t); }
var_dump($fds() - $before);
$t = TagCache::create(['pool_size' => 1, 'password' => 'accepted-when-auth-is-off']);
var_dump($t->get('phpt_life'));
try { clone $t; } catch (Error $e) { echo get_class($e), "\n"; }
?>
--EXPECT--
int(0)
string(1) "v"
Error
