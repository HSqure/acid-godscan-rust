export async function loadScene(projectId: string): Promise<string> {
  return localStorage.getItem(`scene:${projectId}`) ?? "";
}
