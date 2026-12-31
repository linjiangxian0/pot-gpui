param(
    [string[]] $URLS,
    [string] $PLAIN_TEXT,
    [string] $URLENCODED_TEXT,
    [string] $HTMLENCODED_TEXT
)

if ([string]::IsNullOrWhiteSpace($PLAIN_TEXT)) {
    exit 0
}

$port = 60828
$cfgPath = Join-Path $env:APPDATA "pot-gpui\config.json"
if ([System.IO.File]::Exists($cfgPath)) {
    try {
        $raw = [System.IO.File]::ReadAllText($cfgPath, [System.Text.Encoding]::UTF8)
        $m = [regex]::Match($raw, '"server_port"\s*:\s*(\d+)')
        if ($m.Success) {
            $parsedPort = [int]$m.Groups[1].Value
            if ($parsedPort -ge 1 -and $parsedPort -le 65535) {
                $port = $parsedPort
            }
        }
    } catch {
        # Ignore malformed config and fall back to default port 60828
    }
}

$body = [System.Text.Encoding]::UTF8.GetBytes($PLAIN_TEXT)
$header = [System.Text.Encoding]::ASCII.GetBytes(
    "POST /translate HTTP/1.1`r`nHost: 127.0.0.1:$port`r`nContent-Type: text/plain; charset=utf-8`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n"
)

$client = $null
try {
    $client = New-Object System.Net.Sockets.TcpClient
    $client.NoDelay = $true
    $ar = $client.BeginConnect("127.0.0.1", $port, $null, $null)
    if (-not $ar.AsyncWaitHandle.WaitOne(1500, $false)) {
        exit 0
    }
    $client.EndConnect($ar)
    $stream = $client.GetStream()
    $stream.WriteTimeout = 1500
    $stream.ReadTimeout = 1500
    $stream.Write($header, 0, $header.Length)
    $stream.Write($body, 0, $body.Length)
    $stream.Flush()
    $buf = New-Object byte[] 64
    $null = $stream.Read($buf, 0, $buf.Length)
} catch {
    # Ignore connection errors if Pot GPUI is not running
} finally {
    if ($null -ne $client) {
        $client.Close()
    }
}
