package gates

import (
	"bytes"
	"io"
	"os"
	"os/exec"
	"sort"
	"sync"
	"syscall"
	"time"
)

type completed struct {
	stdout, stderr []byte
	code           int
	timedOut       bool
}

type lockedBuffer struct {
	mu  sync.Mutex
	buf bytes.Buffer
}

func (b *lockedBuffer) Write(p []byte) (int, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.buf.Write(p)
}

func (b *lockedBuffer) bytes() []byte {
	b.mu.Lock()
	defer b.mu.Unlock()
	return append([]byte(nil), b.buf.Bytes()...)
}

// run is subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=timeout) on POSIX:
// both pipes are read to their end within the timeout. When it strikes first, the process is killed
// (SIGKILL) with its whole group and reaped, and the output read until then is what is left: killed
// alone, as subprocess.run does it, a gate's shell left its cargo and rustc running beside the next
// gate. The child inherits stdin. A process that cannot start raises the OSError.
func run(args []string, cwd string, env map[string]string, timeout time.Duration) completed {
	cmd := exec.Command(args[0], args[1:]...)
	cmd.Dir = cwd
	cmd.Env = envList(env)
	cmd.Stdin = os.Stdin
	cmd.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	outR, outW, err := os.Pipe()
	if err != nil {
		panic(err)
	}
	errR, errW, err := os.Pipe()
	if err != nil {
		panic(err)
	}
	cmd.Stdout, cmd.Stderr = outW, errW
	deadline := time.NewTimer(timeout)
	defer deadline.Stop()
	if err := cmd.Start(); err != nil {
		for _, f := range []*os.File{outR, outW, errR, errW} {
			f.Close()
		}
		panic(err)
	}
	outW.Close()
	errW.Close()
	var stdout, stderr lockedBuffer
	var reading sync.WaitGroup
	for _, p := range []struct {
		r *os.File
		w io.Writer
	}{{outR, &stdout}, {errR, &stderr}} {
		reading.Add(1)
		go func() {
			defer reading.Done()
			io.Copy(p.w, p.r)
		}()
	}
	piped := make(chan struct{})
	go func() {
		reading.Wait()
		close(piped)
	}()
	var waitErr error
	exited := make(chan struct{})
	go func() {
		waitErr = cmd.Wait()
		close(exited)
	}()
	timedOut := false
	select {
	case <-piped:
		select {
		case <-exited:
		case <-deadline.C:
			timedOut = true
		}
	case <-deadline.C:
		timedOut = true
	}
	if timedOut {
		syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL)
		<-exited
		outR.Close()
		errR.Close()
		return completed{stdout: stdout.bytes(), stderr: stderr.bytes(), timedOut: true}
	}
	outR.Close()
	errR.Close()
	return completed{stdout: stdout.bytes(), stderr: stderr.bytes(), code: returnCode(cmd, waitErr)}
}

func returnCode(cmd *exec.Cmd, waitErr error) int {
	state := cmd.ProcessState
	if state == nil {
		if waitErr != nil {
			panic(waitErr)
		}
		return 0
	}
	if ws, ok := state.Sys().(syscall.WaitStatus); ok && ws.Signaled() {
		return -int(ws.Signal())
	}
	return state.ExitCode()
}

func envList(env map[string]string) []string {
	out := make([]string, 0, len(env))
	for k, v := range env {
		out = append(out, k+"="+v)
	}
	sort.Strings(out)
	return out
}
